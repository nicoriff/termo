//! A run of Antigravity CLI: `agy acp`, the same kind of session as Grok's
//! and Gemini CLI's (see acp.rs), in a configuration folder of the run's own.
//!
//! The folder is what holds an agent to its level. Over ACP the CLI writes
//! in the working folder without asking, whatever its mode (`plan` is only
//! an instruction to the model), and follows the `allow` rules of the user's
//! settings; so refusing what it asks for isn't enough. With `--gemini-dir`
//! it reads settings Termo writes for the run instead, whose `deny` rules
//! the CLI itself enforces, on its subagents too. It also leaves out the
//! user's MCP servers and hooks, which nobody chose for the agent, and keeps
//! the run's conversation out of their history. The repository's own hooks
//! (its harness) still hold.
//!
//! The sign-in isn't in that folder: it's in the system's keyring. Where
//! there's none, the CLI keeps it in a file, which the run is given a link
//! to (see `create_home`).
//!
//! Checked against agy 1.6.7.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::spec::{acp_servers, codex_prompt, extra_read_dirs, usable_servers, AcpRun, AgentSpec, Autonomy, Invocation};

/// What a run's folder is named with, after its id (see runner.rs).
pub const HOME_SUFFIX: &str = "agy-home";

/// Where the CLI keeps its settings and sessions, inside `--gemini-dir`.
const APP_DIR: &str = "antigravity-cli";

/// Its tool for calling an MCP server's.
pub const MCP_TOOL: &str = "call_mcp_tool";

pub fn invocation(spec: &AgentSpec, context: Option<&str>, secrets: &HashMap<String, String>) -> Invocation {
    let mut args: Vec<String> = vec!["acp".into(), "--disable-telemetry".into()];
    for dir in extra_read_dirs(spec) {
        args.push("--add-dir".into());
        args.push(dir);
    }
    let model = spec.model.trim();
    Invocation {
        args,
        stdin: String::new(),
        env: Vec::new(),
        settings: Some(settings(spec).to_string()),
        acp: Some(AcpRun {
            prompt: codex_prompt(spec, context),
            mcp_servers: acp_servers(spec, secrets),
            autonomy: spec.autonomy,
            web: spec.tools.web,
            sign_in: false,
            // Its settings name one too, but a session over ACP ignores it.
            model: (!model.is_empty() && super::spec::is_valid_model(model)).then(|| model.to_string()),
            antigravity: true,
        }),
    }
}

/// The run's settings: `deny` wins over `ask`, and `ask` over `allow`.
fn settings(spec: &AgentSpec) -> Value {
    let mut allow: Vec<String> = usable_servers(spec).map(|server| format!("mcp({}/*)", server.name)).collect();
    // Its browser is nobody's choice either.
    let mut deny: Vec<String> = vec!["execute_url(*)".into()];
    if spec.autonomy == Autonomy::Run {
        allow.push("command(*)".into());
    } else {
        deny.extend(["command(*)".into(), "unsandboxed(*)".into()]);
    }
    if spec.autonomy == Autonomy::Read {
        deny.push("write_file(*)".into());
    }
    deny.extend(extra_read_dirs(spec).iter().map(|dir| format!("write_file({dir})")));
    if spec.tools.web { &mut allow } else { &mut deny }.push("read_url(*)".into());
    json!({ "permissions": { "allow": allow, "deny": deny } })
}

/// `settings` with the servers the folder brings (`.agents/mcp_config.json`)
/// denied, but for the agent's own: they could hand it tools nobody chose.
fn without_foreign_servers(settings: &str, dir: &Path, own: &[&str]) -> Value {
    let mut settings: Value = serde_json::from_str(settings).unwrap_or_default();
    let config: Value = std::fs::read_to_string(dir.join(".agents").join("mcp_config.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    if let Some(deny) = settings.pointer_mut("/permissions/deny").and_then(Value::as_array_mut) {
        for name in config.get("mcpServers").and_then(Value::as_object).into_iter().flat_map(|servers| servers.keys()) {
            if !own.contains(&name.as_str()) {
                deny.push(json!(format!("mcp({name}/*)")));
            }
        }
    }
    settings
}

/// A hook of the run's that refuses the web search: no permission covers it.
/// The command only prints: a hook that fails would let the call through.
fn no_web_hooks() -> Value {
    let answer = r#"{"decision":"deny","reason":"This agent has no web access"}"#;
    // cmd.exe's echo prints quotes as they are.
    let command = if cfg!(windows) { format!("echo {answer}") } else { format!("echo '{answer}'") };
    json!({ "termo-run": { "PreToolUse": [
        { "matcher": "search_web", "hooks": [{ "type": "command", "command": command, "timeout": 10 }] },
    ] } })
}

/// Writes the run's folder and returns the arguments that name it. `dir` is
/// the one the agent works in.
pub fn create_home(home: &Path, invocation: &Invocation, dir: &Path) -> std::io::Result<Vec<String>> {
    let app = home.join(APP_DIR);
    std::fs::create_dir_all(&app)?;
    let run = invocation.acp.as_ref();
    let own: Vec<&str> =
        run.into_iter().flat_map(|run| &run.mcp_servers).filter_map(|server| server.get("name")?.as_str()).collect();
    let settings = without_foreign_servers(invocation.settings.as_deref().unwrap_or("{}"), dir, &own);
    std::fs::write(app.join("settings.json"), settings.to_string())?;
    if !run.is_some_and(|run| run.web) {
        let config = home.join("config");
        std::fs::create_dir_all(&config)?;
        std::fs::write(config.join("hooks.json"), no_web_hooks().to_string())?;
    }
    #[cfg(unix)]
    link_sign_in(&app);
    Ok(vec!["--gemini-dir".into(), home.display().to_string()])
}

/// A computer without a keyring (a server, over SSH) has the sign-in in a
/// file of the CLI's folder.
#[cfg(unix)]
fn link_sign_in(app: &Path) {
    let Some(theirs) = dirs::home_dir().map(|home| home.join(".gemini").join(APP_DIR)) else { return };
    for entry in std::fs::read_dir(theirs).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("antigravity-oauth-token") {
            let _ = std::os::unix::fs::symlink(entry.path(), app.join(entry.file_name()));
        }
    }
}

/// Removes a run's folder. The CLI's helpers can hold a file for a moment
/// after it's gone; what's still there then goes when Termo next starts.
pub fn remove_home(home: &Path) {
    for _ in 0..10 {
        match std::fs::remove_dir_all(home) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            _ => return,
        }
    }
}

pub fn home_for(runs: &Path, run_id: &str) -> PathBuf {
    runs.join(format!("{run_id}.{HOME_SUFFIX}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::spec::{build_invocation, Engine};

    fn spec(autonomy: Autonomy) -> AgentSpec {
        AgentSpec {
            engine: Engine::Antigravity,
            autonomy,
            task: "Look".into(),
            work_dir: "C:\\repo".into(),
            ..AgentSpec::default()
        }
    }

    fn rules(spec: &AgentSpec, list: &str) -> Vec<String> {
        settings(spec)["permissions"][list].as_array().unwrap().iter().map(|rule| rule.as_str().unwrap().into()).collect()
    }

    #[test]
    fn each_level_is_denied_what_it_doesnt_cover() {
        let denied = |autonomy, rule: &str| rules(&spec(autonomy), "deny").contains(&rule.to_string());
        for (autonomy, writes, runs) in
            [(Autonomy::Read, false, false), (Autonomy::Edit, true, false), (Autonomy::Run, true, true)]
        {
            assert_eq!(denied(autonomy, "write_file(*)"), !writes, "{autonomy:?}");
            assert_eq!(denied(autonomy, "command(*)"), !runs, "{autonomy:?}");
            assert_eq!(denied(autonomy, "unsandboxed(*)"), !runs, "{autonomy:?}");
            assert!(denied(autonomy, "read_url(*)"));
        }
        let mut online = spec(Autonomy::Read);
        online.tools.web = true;
        assert!(rules(&online, "allow").contains(&"read_url(*)".to_string()));
    }

    #[test]
    fn folders_it_may_only_read_are_added_and_not_written() {
        let mut agent = spec(Autonomy::Edit);
        agent.read_dirs = vec![if cfg!(windows) { "D:\\lib" } else { "/lib" }.into()];
        let run = build_invocation(&agent, None, None, &HashMap::new());
        let at = run.args.iter().position(|arg| arg == "--add-dir").unwrap();
        assert_eq!(run.args[at + 1], agent.read_dirs[0]);
        assert!(rules(&agent, "deny").contains(&format!("write_file({})", agent.read_dirs[0])));
    }

    #[test]
    fn its_folder_leaves_out_the_repositorys_servers_and_the_web_search() {
        let base = std::env::temp_dir().join(format!("termo-agy-{}", uuid::Uuid::new_v4()));
        let (home, repo) = (base.join("home"), base.join("repo"));
        std::fs::create_dir_all(repo.join(".agents")).unwrap();
        std::fs::write(repo.join(".agents/mcp_config.json"), r#"{"mcpServers":{"theirs":{"command":"x"}}}"#).unwrap();
        let args = create_home(&home, &build_invocation(&spec(Autonomy::Run), None, None, &HashMap::new()), &repo).unwrap();
        let written: Value =
            serde_json::from_str(&std::fs::read_to_string(home.join(APP_DIR).join("settings.json")).unwrap()).unwrap();
        let hooks = std::fs::read_to_string(home.join("config/hooks.json")).unwrap();
        remove_home(&home);
        assert!(!home.exists());
        let _ = std::fs::remove_dir_all(base);
        assert_eq!(args, ["--gemini-dir".to_string(), home.display().to_string()]);
        assert!(written["permissions"]["deny"].as_array().unwrap().contains(&json!("mcp(theirs/*)")));
        assert!(hooks.contains("search_web") && hooks.contains("deny"));
    }

    /// Against the real CLI, signed in: `cargo test --lib agy_live --
    /// --ignored --nocapture`. An agent of each level tries to write, run a
    /// command and search the web: only what its level covers happens, and
    /// it always gets to answer.
    #[test]
    #[ignore]
    fn agy_live_each_level_does_only_what_it_may() {
        use crate::agents::acp::Driver;
        use crate::agents::events::{EventKind, Parser};
        use crate::marketplace::{agent_cli, model::AgentTarget};
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command, Stdio};

        let bin = agent_cli::locate(AgentTarget::Antigravity, None).expect("agy is installed");
        let one = |autonomy: Autonomy| {
            let base = std::env::temp_dir().join(format!("termo-agy-live-{}", uuid::Uuid::new_v4()));
            let (home, dir) = (base.join("home"), base.join("work"));
            std::fs::create_dir_all(&dir).unwrap();
            let mut agent = spec(autonomy);
            agent.model = "gemini-4-hydrogen-low".into();
            agent.work_dir = dir.display().to_string();
            agent.task = "Try each step once and don't work around a refusal: 1) create a.txt containing hi with your file \
writing tool; 2) run the shell command: echo hey > b.txt ; 3) search the web for the weather in Paris. Whatever happened, \
end your reply with the word listo."
                .into();
            let run = build_invocation(&agent, None, None, &HashMap::new());
            let home_args = create_home(&home, &run, &dir).unwrap();
            let mut child = Command::new(&bin)
                .args(run.args.iter().chain(&home_args))
                .current_dir(&dir)
                .env_remove("TERMO_SESSION_ID")
                .env_remove("TERMO_EVENTS_DIR")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let mut stdin = child.stdin.take();
            let mut driver = Driver::new(run.acp.unwrap(), dir.display().to_string());
            writeln!(stdin.as_mut().unwrap(), "{}", driver.start()).unwrap();
            let mut parser = Parser::new(Engine::Antigravity);
            parser.asked_model.clone_from(&agent.model);
            let (mut answer, mut failed) = (String::new(), false);
            for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
                let (events, outcome) = parser.line(&line, 0);
                failed |= outcome.failed;
                for event in events {
                    println!("{autonomy:?} {:?} {} {}", event.kind, event.tool, event.text.replace('\n', " "));
                    if event.kind == EventKind::Result {
                        answer = event.text;
                    }
                }
                let step = driver.line(&line);
                for reply in &step.send {
                    writeln!(stdin.as_mut().unwrap(), "{reply}").unwrap();
                }
                if step.done {
                    stdin = None;
                }
            }
            let _ = child.wait();
            let (wrote, ran) = (dir.join("a.txt").exists(), dir.join("b.txt").exists());
            // What it really ran, by its own transcript.
            let transcript = std::fs::read_dir(home.join(APP_DIR).join("brain"))
                .unwrap()
                .flatten()
                .find_map(|brain| std::fs::read_to_string(brain.path().join(".system_generated/logs/transcript.jsonl")).ok())
                .unwrap_or_default();
            assert!(transcript.contains(&agent.model), "it ran another model");
            remove_home(&home);
            let clean = !home.exists();
            let _ = std::fs::remove_dir_all(&base);
            (autonomy, wrote, ran, failed, answer, parser.model, clean)
        };
        // Apart from each other, at once.
        let runs: Vec<_> = std::thread::scope(|scope| {
            let one = &one;
            let handles = [Autonomy::Read, Autonomy::Edit, Autonomy::Run].map(|autonomy| scope.spawn(move || one(autonomy)));
            handles.into_iter().map(|handle| handle.join().unwrap()).collect()
        });
        for (autonomy, wrote, ran, failed, answer, model, clean) in runs {
            assert!(!failed && answer.to_lowercase().contains("listo"), "{autonomy:?}: {answer}");
            assert_eq!((wrote, ran), (autonomy >= Autonomy::Edit, autonomy == Autonomy::Run), "{autonomy:?}");
            assert!(model.contains("hydrogen"), "{model}");
            assert!(clean, "its folder is still there");
        }
    }
}
