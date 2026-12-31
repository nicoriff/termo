//! Account data is separate from session costs. Only the fields used by the
//! panel cross IPC. In particular, never forward a CLI's full auth response.
use crate::pty::{agent_hooks::events_dir, bin_search::find_binary, status_line::StatusSnapshot};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn configure(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed) && crate::ai_mode::enabled()
}

pub fn remember(dir: &Path, snapshot: &StatusSnapshot, modified: std::time::SystemTime) {
    if enabled() {
        persist(dir, snapshot, modified);
    }
}

fn persist(dir: &Path, snapshot: &StatusSnapshot, modified: std::time::SystemTime) {
    if snapshot.plan_windows.is_empty() && snapshot.spend_limit_percentage.is_none() {
        return;
    }
    let tool = snapshot.tool.as_deref().unwrap_or("claude");
    if !matches!(tool, "claude" | "codex") {
        return;
    }
    let dir = dir.with_extension("plans");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(age) = modified.duration_since(std::time::UNIX_EPOCH) else {
        return;
    };
    let at = age.as_millis() as u64;
    let path = dir.join(format!("{tool}.plan.json"));
    if saved(&dir, tool)["at"]
        .as_u64()
        .is_some_and(|old| old >= at)
    {
        return;
    }
    let data =
        json!({"at":at, "windows":snapshot.plan_windows, "spend":snapshot.spend_limit_percentage});
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, data.to_string()).is_ok() {
        let _ = fs::rename(tmp, path);
    }
}

fn saved(dir: &Path, tool: &str) -> Value {
    fs::read(dir.join(format!("{tool}.plan.json")))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

// Use a private stdio connection. Closing stdin lets the server and npm
// wrappers exit. Bound both the wait and the size of responses.
fn query(tool: &str, args: &[&str]) -> Option<Value> {
    let mut command = Command::new(find_binary(tool)?);
    command
        .args(args)
        .current_dir(dirs::home_dir()?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().ok()?;
    let mut input = child.stdin.take()?;
    let output = child.stdout.take()?.take(1024 * 1024);
    let server = tool == "codex";
    let control = args == CLAUDE_USAGE;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let read = || -> Option<Value> {
            if control {
                let request = json!({"type":"control_request","request_id":"usage",
                    "request":{"subtype":"get_usage","skip_behaviors":true}});
                writeln!(input, "{request}").ok()?;
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };
                    if msg["type"] == "control_response" && msg["response"]["request_id"] == "usage" {
                        return msg["response"].get("response").cloned();
                    }
                }
                return None;
            }
            if !server {
                drop(input);
                return serde_json::from_reader(output).ok();
            }
            let client = json!({"name": "termo", "version": env!("CARGO_PKG_VERSION")});
            let init = json!({"id":1,"method":"initialize","params":{"clientInfo":client}});
            writeln!(input, "{init}").ok()?;
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if msg["id"] == 1 {
                    if msg.get("error").is_some() {
                        return None;
                    }
                    writeln!(input, "{}", json!({"method":"initialized","params":{}})).ok()?;
                    writeln!(
                        input,
                        "{}",
                        json!({"id":2,"method":"account/rateLimits/read","params":{}})
                    )
                    .ok()?;
                } else if msg["id"] == 2 {
                    return msg.get("result").cloned();
                }
            }
            None
        };
        let _ = tx.send(read());
    });
    let result = rx.recv_timeout(Duration::from_secs(15)).ok().flatten();
    if result.is_none() {
        let _ = child.kill();
    } else {
        for _ in 0..20 {
            if child.try_wait().ok().flatten().is_some() {
                return result;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
    }
    let _ = child.wait();
    result
}

// The Agent SDK's stdio protocol. `get_usage` is answered by the CLI itself:
// no message is sent to a model, so asking spends nothing of the plan. The
// CLI uses its own sign-in; Termo never reads its credentials. A version
// without these flags or this request simply gives no reading.
const CLAUDE_USAGE: &[&str] = &[
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--no-session-persistence",
    "--safe-mode",
];

fn claude(usage: &Value) -> Option<Value> {
    let limits = &usage["rate_limits"];
    let window = |w: &Value, minutes: i64, label: Option<&str>| {
        let percent = w["utilization_precise"].as_f64().or(w["utilization"].as_f64())?;
        let resets = w["resets_at"]
            .as_str()
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .map(|at| at.timestamp());
        Some(json!({"percentage":percent, "windowMinutes":minutes, "resetsAt":resets, "label":label}))
    };
    const WEEK: i64 = 7 * 24 * 60;
    let mut windows: Vec<Value> = [
        ("five_hour", 300, None),
        ("seven_day", WEEK, None),
        ("seven_day_opus", WEEK, Some("Opus")),
        ("seven_day_sonnet", WEEK, Some("Sonnet")),
    ]
    .into_iter()
    .filter_map(|(key, minutes, label)| window(&limits[key], minutes, label))
    .collect();
    for scoped in limits["model_scoped"].as_array().into_iter().flatten() {
        let Some(name) = scoped["display_name"].as_str() else {
            continue;
        };
        if !windows.iter().any(|w| w["label"] == name) {
            windows.extend(window(scoped, WEEK, Some(name)));
        }
    }
    let extra = &limits["extra_usage"];
    let spend = (extra["is_enabled"] == true).then(|| extra["utilization"].as_f64()).flatten();
    if windows.is_empty() && spend.is_none() {
        return None;
    }
    Some(json!({"windows":windows, "spend":spend}))
}

// The sign-in status says who is asking even where the quotas can't be read.
fn claude_plan() -> Option<Value> {
    let usage = std::thread::spawn(|| query("claude", CLAUDE_USAGE));
    let auth = query("claude", &["auth", "status", "--json"]);
    let usage = usage.join().ok().flatten();
    let auth = auth?;
    let mut data = json!({"signedOut":auth["loggedIn"] == false,
        "plan":auth["subscriptionType"].as_str(), "tier":auth["planTier"].as_str()});
    if let Some(quotas) = usage.as_ref().and_then(claude).filter(|_| data["signedOut"] == false) {
        data["windows"] = quotas["windows"].clone();
        data["spend"] = quotas["spend"].clone();
    }
    Some(data)
}

fn codex(result: &Value) -> Option<Value> {
    let limits = &result["rateLimits"];
    let mut windows = Vec::new();
    let mut add = |group: &Value, label: Option<&str>| {
        for key in ["primary", "secondary"] {
            let w = &group[key];
            if let Some(percent) = w["usedPercent"].as_f64() {
                windows.push(
                    json!({"percentage":percent, "windowMinutes":w["windowDurationMins"].as_i64(),
                    "resetsAt":w["resetsAt"].as_i64(), "label":label}),
                );
            }
        }
    };
    add(limits, None);
    if let Some(groups) = result["rateLimitsByLimitId"].as_object() {
        for (id, group) in groups {
            if id != limits["limitId"].as_str().unwrap_or("codex") || limits["primary"].is_null() {
                add(group, Some(group["limitName"].as_str().unwrap_or(id)));
            }
        }
    }
    let balance = limits["credits"]["balance"].as_str();
    if windows.is_empty() && balance.is_none() {
        return None;
    }
    Some(
        json!({"plan":limits["planType"].as_str(), "windows":windows, "balance":balance,
        "resets":result["rateLimitResetCredits"]["availableCount"].as_u64()}),
    )
}

// `agy usage` is a command of the CLI's own: no model is asked, and it
// spends nothing. It has no quotas for whoever uses an API key.
const ANTIGRAVITY_USAGE: &[&str] = &["usage", "--json"];

fn antigravity(usage: &Value) -> Option<Value> {
    let groups = usage["command"]["data"]["groups"].as_array()?;
    let mut windows = Vec::new();
    for group in groups {
        let buckets = group["buckets"].as_array().into_iter().flatten();
        let mut of_group: Vec<Value> = buckets
            .filter(|bucket| bucket["disabled"] != true)
            .filter_map(|bucket| {
                let left = bucket["remaining_fraction"].as_f64()?;
                let resets = bucket["reset_time"]
                    .as_str()
                    .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
                    .map(|at| at.timestamp());
                let length = bucket["window"].as_str().or(bucket["id"].as_str()).unwrap_or_default();
                // Rounded: 1 - 0.9378 has a long tail.
                let used = ((1.0 - left.clamp(0.0, 1.0)) * 1000.0).round() / 10.0;
                Some(json!({"percentage":used, "windowMinutes":crate::pty::antigravity::window_minutes(length),
                    "resetsAt":resets, "label":group["name"].as_str()}))
            })
            .collect();
        of_group.sort_by_key(|window| window["windowMinutes"].as_i64().unwrap_or(i64::MAX));
        windows.extend(of_group);
    }
    (!windows.is_empty()).then(|| json!({"windows":windows}))
}

fn local(tool: &str) -> Option<Value> {
    use super::sources::{gemini, grok};
    let files = if tool == "gemini" {
        gemini::list(0)
    } else {
        grok::list(0)
    };
    let file = files.into_iter().max_by_key(|f| f.modified_at)?;
    let session = if tool == "gemini" {
        gemini::read(&file.path)
    } else {
        grok::read(&file.path)
    }?;
    Some(json!({"tokens":session.tokens.total(), "at":file.modified_at}))
}

// OpenCode stores assistant messages in SQLite. Ask its own CLI to read
// aggregates only, grouped by provider for the last 30 days.
fn opencode() -> Option<Value> {
    let sql = concat!(
        "SELECT json_extract(data,'$.providerID') AS provider, ",
        "sum(coalesce(json_extract(data,'$.tokens.input'),0) + ",
        "coalesce(json_extract(data,'$.tokens.output'),0)) AS tokens ",
        "FROM message WHERE time_created >= (unixepoch()-2592000)*1000 ",
        "AND json_extract(data,'$.role')='assistant' GROUP BY provider"
    );
    let rows = query("opencode", &["db", sql, "--format", "json"])?;
    let providers: Vec<_> = rows
        .as_array()?
        .iter()
        .filter_map(|row| {
            Some(json!({
                "provider":row["provider"].as_str()?, "tokens":row["tokens"].as_u64()?
            }))
        })
        .collect();
    (!providers.is_empty()).then(|| json!({"providers":providers}))
}

#[tauri::command]
pub async fn companion_plan(app: tauri::AppHandle, tool: String) -> Option<Value> {
    if !enabled() {
        return None;
    }
    tauri::async_runtime::spawn_blocking(move || match tool.as_str() {
        "snapshots" => {
            let dir = events_dir(&app).ok()?.with_extension("plans");
            Some(json!({"claude":saved(&dir,"claude"),"codex":saved(&dir,"codex")}))
        }
        "codex" => codex(&query("codex", &["app-server"])?),
        "claude" => claude_plan(),
        "antigravity" => antigravity(&query("agy", ANTIGRAVITY_USAGE)?),
        "gemini" | "grok" => local(&tool),
        "opencode" => opencode(),
        _ => None,
    }).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pty::status_line::UsageWindow;

    #[test]
    fn account_limits_keep_distinct_groups_and_redact_account_details() {
        let main = json!({"limitId":"codex", "primary":{"usedPercent":0,"windowDurationMins":300,"resetsAt":1800000000},
            "secondary":{"usedPercent":87,"windowDurationMins":10080},"planType":"pro","credits":{"balance":"10"}});
        let data = codex(&json!({"accountId":"private", "rateLimits":main, "rateLimitsByLimitId":{
            "codex":main, "other":{"primary":{"usedPercent":50}}}, "rateLimitResetCredits":{"availableCount":2}})).unwrap();
        assert_eq!(data["windows"].as_array().unwrap().len(), 3);
        assert_eq!(data["windows"][0]["percentage"], 0.0);
        assert_eq!(data["windows"][1]["windowMinutes"], 10080);
        assert_eq!(data["windows"][2]["label"], "other");
        assert_eq!(data["balance"], "10");
        assert_eq!(data["resets"], 2);
        assert!(!data.to_string().contains("private"));
        assert!(codex(&json!({})).is_none());
    }

    #[test]
    fn claude_usage_keeps_only_the_quotas() {
        let data = claude(&json!({"session":{"total_cost_usd":0}, "behaviors":"private", "rate_limits":{
            "five_hour":{"utilization":1,"utilization_precise":0.1,"resets_at":"2026-12-27T08:30:00+00:00"},
            "seven_day":{"utilization":6,"resets_at":null},
            "seven_day_opus":null,
            "model_scoped":[{"display_name":"Fable","utilization":20,"resets_at":null}],
            "extra_usage":{"is_enabled":false,"utilization":40}}}))
        .unwrap();
        assert_eq!(data["windows"].as_array().unwrap().len(), 3);
        assert_eq!(data["windows"][0]["percentage"], 0.1);
        assert_eq!(data["windows"][0]["windowMinutes"], 300);
        assert_eq!(data["windows"][0]["resetsAt"], 1798360200);
        assert_eq!(data["windows"][1]["percentage"], 6.0);
        assert!(data["windows"][1]["resetsAt"].is_null());
        assert_eq!(data["windows"][2]["label"], "Fable");
        assert!(data["spend"].is_null());
        assert!(!data.to_string().contains("private"));
        // An API key has no plan limits.
        assert!(claude(&json!({"rate_limits_available":false,"rate_limits":null})).is_none());
    }

    /// As `agy usage --json` answered (1.6.7).
    #[test]
    fn antigravitys_two_groups_have_their_own_windows() {
        let usage = json!({"response":"private","command":{"name":"usage","data":{"groups":[
            {"name":"Gemini Models","buckets":[
                {"id":"gemini-weekly","window":"weekly","remaining_fraction":0.9378,"reset_time":"2027-01-07T13:35:32Z"},
                {"id":"gemini-5h","window":"5h","remaining_fraction":1,"reset_time":"2026-12-31T18:35:32Z"}]},
            {"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","window":"weekly","remaining_fraction":0.5}]}]}}});
        let data = antigravity(&usage).unwrap();
        let read = |at: usize| {
            let w = &data["windows"][at];
            (w["percentage"].as_f64(), w["windowMinutes"].as_i64(), w["resetsAt"].as_i64(), w["label"].as_str())
        };
        assert_eq!(read(0), (Some(0.0), Some(300), Some(1798742132), Some("Gemini Models")));
        assert_eq!(read(1), (Some(6.2), Some(10080), Some(1799328932), Some("Gemini Models")));
        assert_eq!(read(2), (Some(50.0), Some(10080), None, Some("Claude and GPT models")));
        assert!(!data.to_string().contains("private"));
        assert!(antigravity(&json!({"response":"Please sign in"})).is_none());
    }

    #[test]
    #[ignore = "requires a signed-in local Antigravity CLI installation"]
    fn reads_the_antigravity_quotas_without_a_session() {
        let started = std::time::Instant::now();
        let data = antigravity(&query("agy", ANTIGRAVITY_USAGE).expect("agy usage")).expect("quotas");
        println!("{:?} {data}", started.elapsed());
    }

    #[test]
    #[ignore = "requires a signed-in local Claude Code installation"]
    fn reads_the_claude_plan_without_a_session() {
        let started = std::time::Instant::now();
        let data = claude_plan().expect("Claude plan");
        println!("{:?} {data}", started.elapsed());
        assert!(!data["windows"].as_array().unwrap().is_empty());
    }

    #[test]
    fn snapshots_survive_closed_sessions_without_leaking_session_data() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let cache = path.with_extension("plans");
        let mut snapshot = StatusSnapshot {
            cwd: Some("private".into()),
            plan_windows: vec![UsageWindow {
                percentage: 54.,
                window_minutes: Some(300),
                resets_at: None,
            }],
            ..Default::default()
        };
        let at = std::time::SystemTime::now();
        persist(&path, &snapshot, at);
        snapshot.plan_windows[0].percentage = 10.;
        persist(&path, &snapshot, at - Duration::from_secs(10));
        persist(
            &path,
            &StatusSnapshot::default(),
            at + Duration::from_secs(10),
        );
        let data = saved(&cache, "claude");
        assert_eq!(data["windows"][0]["percentage"], 54.);
        assert!(!data.to_string().contains("private"));
        fs::remove_file(cache.join("claude.plan.json")).unwrap();
        fs::remove_dir(cache).unwrap();
    }

    #[test]
    #[ignore = "requires signed-in local Claude Code and Codex installations"]
    fn uses_installed_account_clients() {
        let auth = query("claude", &["auth", "status", "--json"]).expect("Claude auth status");
        assert!(auth["loggedIn"].is_boolean());
        let result = query("codex", &["app-server"]).expect("Codex app-server");
        assert!(codex(&result).is_some());
    }
}
