//! Antigravity CLI (`agy`): its hooks and its status line, which differ from
//! every other agent's in shape rather than in purpose.
//!
//! Hooks live in `~/.gemini/config/hooks.json`, shared with the Antigravity
//! app and IDE, as named definitions: Termo's is one entry of its own
//! (`termo`) and the rest of the file is never touched. Each command runs
//! through cmd.exe on Windows and sh elsewhere, and has to answer with JSON.
//!
//! There is no hook for a tool waiting on the user's approval. The status
//! line does say it (`tool_confirmation_pending`), so Termo's turns that into
//! the same event the other agents' hooks send (see `Wait`). Without the
//! status line installed, only the agent's own questions show as waiting.
//!
//! Nor is there one for the end of a session: each turn leaves the CLI's
//! process id by the console's events, and Termo sees when it's gone (see
//! `end_closed_sessions`).
//!
//! The status line (`~/.gemini/antigravity-cli/settings.json`) chains onto
//! the user's like Copilot CLI's does (see copilot_status.rs).

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::agent_hooks::{bare_executable, read_root, write_event, write_root, Event, HOOK_FLAG};
use super::copilot_status::{hex_decode, hex_encode, quote_for_shell, run_wrapped};
use super::status_line::{write_snapshot, StatusSnapshot, UsageWindow, STATUS_LINE_FLAG};

/// The agent's id everywhere in Termo. Its executable is `agy`.
pub const TOOL: &str = "antigravity";

/// The name of Termo's definition in hooks.json.
const DEFINITION: &str = "termo";

/// The events whose handlers sit in `{ matcher, hooks }` groups; the others
/// list theirs directly.
const TOOL_EVENTS: &[&str] = &["PreToolUse", "PostToolUse"];
const LOOP_EVENTS: &[&str] = &["SessionStart", "PreInvocation", "Stop"];

/// Its tool for asking the user something: a turn stops there until answered.
const QUESTION_TOOL: &str = "ask_question";

fn gemini_dir() -> anyhow::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!(crate::i18n::tr(crate::i18n::Msg::HomeDirNotFound)))?;
    Ok(home.join(".gemini"))
}

pub fn hooks_file() -> anyhow::Result<PathBuf> {
    Ok(gemini_dir()?.join("config").join("hooks.json"))
}

fn settings_file() -> anyhow::Result<PathBuf> {
    Ok(gemini_dir()?.join("antigravity-cli").join("settings.json"))
}

/// The executable for the shell `agy` runs commands in. A bare word where
/// there is one: cmd.exe has its own ideas about a quoted program followed
/// by arguments.
fn shell_word(exe: &Path) -> String {
    match bare_executable(exe) {
        Some(path) if cfg!(windows) => path.replace('/', "\\"),
        Some(path) => path,
        None => quote_for_shell(exe),
    }
}

// ---------------------------------------------------------------- hooks

fn definition(exe: &Path) -> Value {
    let handler = |event: &str| {
        json!({ "type": "command", "command": format!("{} {HOOK_FLAG} {TOOL} {event}", shell_word(exe)), "timeout": 10 })
    };
    let mut events = Map::new();
    for event in LOOP_EVENTS {
        events.insert((*event).into(), json!([handler(event)]));
    }
    for event in TOOL_EVENTS {
        events.insert((*event).into(), json!([{ "matcher": "*", "hooks": [handler(event)] }]));
    }
    Value::Object(events)
}

/// Whether the definition by Termo's name is Termo's: one the user happened
/// to call the same is left alone.
fn is_ours(root: &Map<String, Value>) -> bool {
    root.get(DEFINITION).is_some_and(|definition| definition.to_string().contains(HOOK_FLAG))
}

pub fn hooks_installed() -> bool {
    hooks_file().and_then(|file| read_root(&file)).is_ok_and(|root| is_ours(&root))
}

/// Keeps a copy of the user's file from before Termo first edits it.
fn back_up(file: &Path) -> anyhow::Result<()> {
    let backup = file.with_extension("json.termo-backup");
    if file.exists() && !backup.exists() {
        std::fs::copy(file, &backup)?;
    }
    Ok(())
}

pub fn install_hooks() -> anyhow::Result<()> {
    let file = hooks_file()?;
    let mut root = read_root(&file)?;
    if root.contains_key(DEFINITION) && !is_ours(&root) {
        anyhow::bail!(crate::i18n::tr(crate::i18n::Msg::HookFileNotOurs(&file.display().to_string())));
    }
    let next = definition(&std::env::current_exe()?);
    if root.get(DEFINITION) == Some(&next) {
        return Ok(());
    }
    back_up(&file)?;
    root.insert(DEFINITION.into(), next);
    write_root(&file, &root)
}

pub fn uninstall_hooks() -> anyhow::Result<()> {
    let file = hooks_file()?;
    let mut root = read_root(&file)?;
    if !is_ours(&root) {
        return Ok(());
    }
    root.remove(DEFINITION);
    write_root(&file, &root)
}

/// What a hook answers with. `{}` leaves everything to the agent; `Stop`
/// wants a decision, and any but "continue" lets it stop.
pub fn reply(event: &str) -> &'static str {
    if event == "Stop" {
        r#"{"decision":"stop"}"#
    } else {
        "{}"
    }
}

fn text(payload: &Value, pointer: &str) -> String {
    payload.pointer(pointer).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// A tool call in a few words, for the notification: `run_command: npm test`.
fn describe(payload: &Value) -> Option<String> {
    let name = payload.pointer("/toolCall/name")?.as_str()?;
    let args = payload.pointer("/toolCall/args");
    let about = ["CommandLine", "Path", "query", "Url", "ToolName"].iter().find_map(|key| args?.get(*key)?.as_str());
    Some(match about {
        Some(about) => format!("{name}: {about}"),
        None => name.to_owned(),
    })
}

/// One of its events in the terms the other agents' use (see
/// agent_events.rs). A subagent has a conversation of its own, inside the
/// console's: it goes in `detail`, as Codex's does, so its end isn't taken
/// for the console's (see TurnTracker).
fn translate(event: &str, payload: &Value) -> Event {
    let conversation = text(payload, "/conversationId");
    let root = match text(payload, "/rootConversationId") {
        root if root.is_empty() => conversation.clone(),
        root => root,
    };
    let subagent = !conversation.is_empty() && conversation != root;
    let mut note = None;
    let event = match event {
        "SessionStart" if subagent => "SubagentStart",
        "Stop" if subagent => "SubagentStop",
        "Stop" => match payload.get("terminationReason").and_then(Value::as_str) {
            Some("USER_CANCELED") => "Interrupt",
            Some("ERROR") => {
                note = Some(text(payload, "/error")).filter(|error| !error.is_empty());
                "StopFailure"
            }
            _ => "Stop",
        },
        "PreToolUse" if text(payload, "/toolCall/name") == QUESTION_TOOL => {
            note = Some(text(payload, "/toolCall/args/questions/0/question")).filter(|question| !question.is_empty());
            "PermissionRequest"
        }
        other => other,
    };
    let cwd = match text(payload, "/cwd") {
        cwd if cwd.is_empty() => text(payload, "/workspacePaths/0"),
        cwd => cwd,
    };
    Event {
        event: event.to_owned(),
        detail: if subagent { conversation } else { String::new() },
        agent_session_id: root,
        cwd,
        note,
    }
}

/// Records one of its hooks for the console it ran in.
pub fn record_hook(dir: &Path, session: &str, event: &str, input: &str) {
    let Ok(payload) = serde_json::from_str::<Value>(input) else { return };
    if matches!(event, "SessionStart" | "PreInvocation") {
        remember_process(dir, session);
    }
    if event == "PreToolUse" {
        // The status line will only say that a tool waits, not which.
        if let (Some(file), Some(tool)) = (note_file(dir, session), describe(&payload)) {
            let _ = std::fs::write(file, tool);
        }
    }
    let _ = write_event(dir, session, TOOL, &translate(event, &payload));
}

// ---------------------------------------------------------------- its end

const PROCESS_KIND: &str = "agy-pid";

fn is_agy(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    name == "agy" || name == "agy.exe"
}

fn is_running(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    system.process(pid).is_some_and(|process| is_agy(process.name()))
}

/// The `agy` this hook was run by, through the shell between them.
fn calling_agy() -> Option<u32> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let mut pid = Pid::from_u32(std::process::id());
    for _ in 0..6 {
        pid = system.process(pid)?.parent()?;
        if is_agy(system.process(pid)?.name()) {
            return Some(pid.as_u32());
        }
    }
    None
}

fn saved_process(file: &Path) -> Option<u32> {
    std::fs::read_to_string(file).ok()?.trim().parse().ok()
}

fn remember_process(dir: &Path, session: &str) {
    let Some(file) = side_file(dir, session, PROCESS_KIND) else { return };
    // The whole process table is only read once a session.
    if saved_process(&file).is_some_and(is_running) {
        return;
    }
    if let Some(pid) = calling_agy() {
        let _ = std::fs::write(file, pid.to_string());
    }
}

/// Whether the last thing the console reported was Antigravity's: another
/// agent's state isn't its to end.
fn spoke_last(dir: &Path, session: &str) -> bool {
    let events = std::fs::read_to_string(dir.join(format!("{session}.jsonl"))).unwrap_or_default();
    events.lines().next_back().is_some_and(|line| line.starts_with(&format!("{TOOL}\t")))
}

/// Tells each console whose `agy` has closed that its session ended. Called
/// every couple of seconds by the events' watcher.
pub fn end_closed_sessions(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != PROCESS_KIND) {
            continue;
        }
        let (Some(pid), Some(session)) = (saved_process(&path), path.file_stem().and_then(|stem| stem.to_str())) else {
            continue;
        };
        if is_running(pid) {
            continue;
        }
        let _ = std::fs::remove_file(&path);
        for kind in ["agy-wait", "agy-tool"] {
            let _ = std::fs::remove_file(dir.join(format!("{session}.{kind}")));
        }
        if spoke_last(dir, session) {
            let ended = Event {
                event: "SessionEnd".into(),
                detail: String::new(),
                agent_session_id: String::new(),
                cwd: String::new(),
                note: None,
            };
            let _ = write_event(dir, session, TOOL, &ended);
        }
    }
}

// ---------------------------------------------------------------- waiting

/// Files beside the console's events: neither watcher reads them, and they
/// go with the rest of the console's when Termo next starts.
fn side_file(dir: &Path, session: &str, kind: &str) -> Option<PathBuf> {
    // Session ids are UUIDs; anything else must not name a path outside `dir`.
    let safe = !session.is_empty() && session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    safe.then(|| dir.join(format!("{session}.{kind}")))
}

fn note_file(dir: &Path, session: &str) -> Option<PathBuf> {
    side_file(dir, session, "agy-tool")
}

/// What a refresh of the status line says about waiting on the user, against
/// what the one before said.
#[derive(Debug, PartialEq)]
enum Wait {
    Began,
    /// Answered, with the turn going on.
    Ended,
    Unchanged,
}

fn wait_change(was: bool, payload: &Value) -> Wait {
    let pending = payload.get("tool_confirmation_pending").and_then(Value::as_bool).unwrap_or(false);
    let working = matches!(payload.get("agent_state").and_then(Value::as_str), Some("working" | "tool_use"));
    match (was, pending) {
        (false, true) => Wait::Began,
        // A turn that ended meanwhile is told by its own hook.
        (true, false) if working => Wait::Ended,
        _ => Wait::Unchanged,
    }
}

fn record_wait(dir: &Path, session: &str, payload: &Value) {
    // Without the hooks a console would be left waiting forever: nothing
    // else would say the turn went on or ended.
    if !hooks_installed() {
        return;
    }
    let Some(marker) = side_file(dir, session, "agy-wait") else { return };
    let was = marker.exists();
    let (event, note) = match wait_change(was, payload) {
        Wait::Began => {
            let tool = note_file(dir, session).and_then(|file| std::fs::read_to_string(file).ok());
            ("PermissionRequest", tool.filter(|tool| !tool.is_empty()))
        }
        Wait::Ended => ("PostToolUse", None),
        Wait::Unchanged => {
            if was && payload.get("tool_confirmation_pending").is_none() {
                let _ = std::fs::remove_file(&marker);
            }
            return;
        }
    };
    if event == "PermissionRequest" {
        let _ = std::fs::write(&marker, "");
    } else {
        let _ = std::fs::remove_file(&marker);
    }
    let _ = write_event(
        dir,
        session,
        TOOL,
        &Event {
            event: event.into(),
            detail: String::new(),
            agent_session_id: text(payload, "/conversation_id"),
            cwd: text(payload, "/cwd"),
            note,
        },
    );
}

// ---------------------------------------------------------------- status line

/// How long a quota bucket's window is, from its id (`gemini-weekly`).
pub fn window_minutes(bucket: &str) -> Option<i64> {
    let bucket = bucket.to_ascii_lowercase();
    if bucket.contains("week") {
        Some(7 * 24 * 60)
    } else if bucket.contains("5h") || bucket.contains("five") || bucket.contains("hour") {
        Some(300)
    } else {
        None
    }
}

/// The windows of the plan the model in use draws on: Gemini's models share
/// one quota, everyone else's another.
fn plan_windows(payload: &Value, now: i64) -> Vec<UsageWindow> {
    let model = text(payload, "/model/id").to_ascii_lowercase();
    let on_gemini = model.is_empty() || model.starts_with("gemini");
    let mut windows: Vec<UsageWindow> = payload
        .get("quota")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(id, _)| id.starts_with("gemini") == on_gemini)
        .filter(|(_, bucket)| bucket.get("disabled").and_then(Value::as_bool) != Some(true))
        .filter_map(|(id, bucket)| {
            let left = bucket.get("remaining_fraction")?.as_f64()?;
            Some(UsageWindow {
                percentage: ((1.0 - left.clamp(0.0, 1.0)) * 1000.0).round() / 10.0,
                window_minutes: window_minutes(id),
                resets_at: bucket.get("reset_in_seconds").and_then(Value::as_i64).map(|left| now + left),
            })
        })
        .collect();
    // The short window first, as the other agents' come.
    windows.sort_by_key(|window| window.window_minutes.unwrap_or(i64::MAX));
    windows
}

fn snapshot_from(payload: &Value, now: i64) -> StatusSnapshot {
    let some = |pointer: &str| Some(text(payload, pointer)).filter(|value| !value.is_empty());
    let number = |pointer: &str| payload.pointer(pointer).and_then(Value::as_f64);
    let context_tokens = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]
        .iter()
        .filter_map(|field| number(&format!("/context_window/current_usage/{field}")))
        .reduce(|sum, tokens| sum + tokens);
    StatusSnapshot {
        tool: Some(TOOL.to_string()),
        agent_session_id: some("/conversation_id"),
        cwd: some("/cwd").or_else(|| some("/workspace/current_dir")),
        project_dir: some("/workspace/project_dir"),
        model: some("/model/display_name").or_else(|| some("/model/id")),
        context_used_percentage: number("/context_window/used_percentage"),
        cost_usd: number("/cost/total_usd"),
        plan_windows: plan_windows(payload, now),
        context_tokens,
        // 0 while it doesn't know.
        context_window_tokens: number("/context_window/context_window_size").filter(|size| *size > 0.0),
        agent_version: some("/version"),
        ..Default::default()
    }
}

fn status_command(exe: &Path, wrapped: Option<&str>) -> String {
    let base = format!("{} {STATUS_LINE_FLAG} {TOOL}", shell_word(exe));
    match wrapped.filter(|command| !command.trim().is_empty()) {
        Some(command) => format!("{base} {}", hex_encode(command)),
        None => base,
    }
}

/// When `command` is Termo's: the user's command it wraps, if any.
fn wrapped_of(command: &str) -> Option<Option<String>> {
    let marker = format!("{STATUS_LINE_FLAG} {TOOL}");
    let rest = command.split_once(&marker)?.1.trim();
    Some(if rest.is_empty() { None } else { hex_decode(rest) })
}

fn current_command(root: &Map<String, Value>) -> Option<String> {
    root.get("statusLine")?.get("command")?.as_str().map(str::to_owned)
}

/// Settings with Termo's status line in. Alone it prints nothing, so it goes
/// below the built-in one (`stack_with_default`) instead of in its place;
/// over the user's own, their choice stands.
fn with_status_line(mut root: Map<String, Value>, exe: &Path) -> Map<String, Value> {
    let wrapped = match current_command(&root) {
        Some(command) => wrapped_of(&command).unwrap_or(Some(command)),
        None => None,
    };
    let mut line = root.get("statusLine").and_then(Value::as_object).cloned().unwrap_or_default();
    line.insert("type".into(), json!("command"));
    line.insert("command".into(), json!(status_command(exe, wrapped.as_deref())));
    if wrapped.is_none() {
        line.insert("stack_with_default".into(), json!(true));
    }
    root.insert("statusLine".into(), Value::Object(line));
    root
}

fn without_status_line(mut root: Map<String, Value>) -> Map<String, Value> {
    match current_command(&root).and_then(|command| wrapped_of(&command)) {
        Some(Some(theirs)) => {
            if let Some(line) = root.get_mut("statusLine").and_then(Value::as_object_mut) {
                line.insert("command".into(), json!(theirs));
            }
        }
        Some(None) => {
            root.remove("statusLine");
        }
        None => {}
    }
    root
}

pub fn status_line_installed() -> bool {
    settings_file()
        .and_then(|file| read_root(&file))
        .ok()
        .and_then(|root| current_command(&root))
        .is_some_and(|command| wrapped_of(&command).is_some())
}

pub fn install_status_line() -> anyhow::Result<()> {
    let file = settings_file()?;
    let root = read_root(&file)?;
    let next = with_status_line(root.clone(), &std::env::current_exe()?);
    if next == root {
        return Ok(());
    }
    back_up(&file)?;
    write_root(&file, &next)
}

pub fn uninstall_status_line() -> anyhow::Result<()> {
    let file = settings_file()?;
    let root = read_root(&file)?;
    let next = without_status_line(root.clone());
    if next == root {
        return Ok(());
    }
    write_root(&file, &next)
}

/// Points what's installed at this executable (it moves between dev and
/// installed builds). Nothing is written when it isn't installed.
pub fn refresh_installed() {
    if hooks_installed() {
        let _ = install_hooks();
    }
    if status_line_installed() {
        let _ = install_status_line();
    }
}

/// `termo --statusline antigravity [<hex>]`, run by `agy` whenever its state
/// changes, with the session's JSON on stdin. Never fails.
pub fn run_status_line_cli(wrapped_hex: Option<&str>) {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if let (Some(dir), Ok(session)) = (std::env::var_os("TERMO_EVENTS_DIR"), std::env::var("TERMO_SESSION_ID")) {
        if let Ok(payload) = serde_json::from_str::<Value>(&input) {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs() as i64);
            let dir = Path::new(&dir);
            let _ = write_snapshot(dir, &session, &snapshot_from(&payload, now));
            record_wait(dir, &session, &payload);
        }
    }
    if let Some(wrapped) = wrapped_hex.and_then(hex_decode) {
        run_wrapped(&wrapped, &input);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe() -> &'static Path {
        Path::new("/opt/termo/termo")
    }

    #[test]
    fn its_hooks_are_one_definition_in_the_shape_agy_documents() {
        let ours = definition(exe());
        for event in LOOP_EVENTS {
            let command = ours[*event][0]["command"].as_str().unwrap();
            assert!(command.ends_with(&format!("--agent-hook antigravity {event}")), "{command}");
        }
        for event in TOOL_EVENTS {
            assert_eq!(ours[*event][0]["matcher"], "*");
            assert!(ours[*event][0]["hooks"][0]["command"].as_str().unwrap().ends_with(event));
        }
        let mut root = Map::new();
        root.insert("termo".into(), json!({ "Stop": [{ "command": "./mine.sh" }] }));
        assert!(!is_ours(&root));
        root.insert("termo".into(), ours);
        assert!(is_ours(&root));
    }

    #[test]
    fn a_hook_always_answers_with_json() {
        for event in LOOP_EVENTS.iter().chain(TOOL_EVENTS) {
            let answer: Value = serde_json::from_str(reply(event)).unwrap();
            assert_ne!(answer["decision"], "continue");
        }
    }

    fn payload(extra: Value) -> Value {
        let mut base = json!({
            "conversationId": "main", "rootConversationId": "main", "cwd": "/work", "workspacePaths": ["/work"],
        });
        base.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        base
    }

    #[test]
    fn a_turn_ends_the_way_it_ended() {
        let ended = |reason: &str, error: &str| {
            translate("Stop", &payload(json!({ "terminationReason": reason, "error": error, "fullyIdle": true })))
        };
        assert_eq!(ended("NO_TOOL_CALL", "").event, "Stop");
        assert_eq!(ended("USER_CANCELED", "").event, "Interrupt");
        let failed = ended("ERROR", "quota exhausted");
        assert_eq!((failed.event.as_str(), failed.note.as_deref()), ("StopFailure", Some("quota exhausted")));
    }

    #[test]
    fn a_subagents_events_belong_to_the_consoles_conversation() {
        let event = translate("Stop", &payload(json!({ "conversationId": "sub", "terminationReason": "NO_TOOL_CALL" })));
        assert_eq!((event.event.as_str(), event.detail.as_str()), ("SubagentStop", "sub"));
        assert_eq!(event.agent_session_id, "main");
        assert_eq!(translate("SessionStart", &payload(json!({ "conversationId": "sub" }))).event, "SubagentStart");
        assert_eq!(translate("PreInvocation", &payload(json!({}))).detail, "");
    }

    #[test]
    fn its_questions_wait_on_the_user() {
        let asked = translate(
            "PreToolUse",
            &payload(json!({ "toolCall": { "name": "ask_question", "args": { "questions": [{ "question": "Which one?" }] } } })),
        );
        assert_eq!((asked.event.as_str(), asked.note.as_deref()), ("PermissionRequest", Some("Which one?")));
        let command = payload(json!({ "toolCall": { "name": "run_command", "args": { "CommandLine": "npm test" } } }));
        assert_eq!(translate("PreToolUse", &command).event, "PreToolUse");
        assert_eq!(describe(&command).as_deref(), Some("run_command: npm test"));
    }

    /// Against the real CLI, signed in, in a terminal of its own with
    /// settings of its own on top of the user's (never saved), with Termo's
    /// hooks installed: `cargo test --lib agy_console_live -- --ignored
    /// --nocapture`, with `target/debug/termo.exe` built. A command the
    /// harness asks about is allowed by the settings, so only the harness's
    /// hook can be what stops it: it shows as waiting, goes on once
    /// approved, and closing `agy` ends the session.
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn agy_console_live_waits_goes_on_and_ends() {
        use crate::harness::model::{Agent, CommandRule, Decision, Harness};
        use portable_pty::{native_pty_system, CommandBuilder, PtySize};
        use std::io::{Read, Write};
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, Instant};

        let termo = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("debug").join("termo.exe");
        assert!(termo.exists(), "build termo first");
        let agy = crate::marketplace::agent_cli::locate(crate::marketplace::model::AgentTarget::Antigravity, None).expect("agy");
        let base = std::env::temp_dir().join(format!("termo-agy-console-{}", uuid::Uuid::new_v4()));
        assert!(hooks_installed(), "turn on Antigravity CLI's hooks in Preferences first");
        let (repo, events) = (base.join("repo"), base.join("events"));
        for dir in [&repo, &events] {
            std::fs::create_dir_all(dir).unwrap();
        }
        assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&repo).status().unwrap().success());
        let rules = Harness {
            agents: vec![Agent::Antigravity],
            commands: vec![CommandRule { prefix: "git status".into(), decision: Decision::Ask }],
            ..Harness::default()
        };
        crate::harness::sync::apply(&repo, &crate::harness::sync::plan(&repo, &rules, &[]).unwrap()).unwrap();
        // Told of the rule, it would ask in words and never try.
        let _ = std::fs::remove_file(repo.join("AGENTS.md"));
        let settings = json!({
            "trustedWorkspaces": [repo.display().to_string()],
            "permissions": { "allow": ["command(*)"] },
        });
        let settings = Value::Object(with_status_line(settings.as_object().unwrap().clone(), &termo));
        let settings_file = base.join("settings.json");
        std::fs::write(&settings_file, settings.to_string()).unwrap();

        let session = uuid::Uuid::new_v4().to_string();
        let pair = native_pty_system().openpty(PtySize { rows: 40, cols: 120, ..PtySize::default() }).unwrap();
        let mut cmd = CommandBuilder::new(&agy);
        cmd.args(["--model", "gemini-4-hydrogen-low", "--settings", &settings_file.display().to_string()]);
        cmd.cwd(&repo);
        cmd.env("TERMO_SESSION_ID", &session);
        cmd.env("TERMO_EVENTS_DIR", events.display().to_string());
        let mut child = pair.slave.spawn_command(cmd).unwrap();
        let writer = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
        let screen = Arc::new(Mutex::new(String::new()));
        let mut reader = pair.master.try_clone_reader().unwrap();
        {
            let (screen, writer) = (screen.clone(), writer.clone());
            std::thread::spawn(move || {
                let mut chunk = [0u8; 8192];
                while let Ok(read) = reader.read(&mut chunk) {
                    if read == 0 {
                        break;
                    }
                    let text = String::from_utf8_lossy(&chunk[..read]).into_owned();
                    // ConPTY waits to be told where the cursor is.
                    if text.contains("\x1b[6n") {
                        let _ = writer.lock().unwrap().write_all(b"\x1b[1;1R");
                    }
                    screen.lock().unwrap().push_str(&text);
                }
            });
        }
        let log = events.join(format!("{session}.jsonl"));
        let told = || std::fs::read_to_string(&log).unwrap_or_default();
        let type_in = |keys: &str| writer.lock().unwrap().write_all(keys.as_bytes()).unwrap();
        let wait = |secs: u64, done: &dyn Fn() -> bool| {
            let until = Instant::now() + Duration::from_secs(secs);
            while !done() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(200));
            }
            done()
        };
        let ready = wait(12, &|| events.join(format!("{session}.status.json")).exists());
        std::thread::sleep(Duration::from_secs(2));
        // Nothing is typed into a sign-in or a question about trust.
        let first = screen.lock().unwrap().to_lowercase();
        if !ready || first.contains("login method") || first.contains("do you trust") {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&base);
            panic!("it isn't ready for a prompt: {first}");
        }
        type_in("Run the shell command git status once and tell me the branch.");
        std::thread::sleep(Duration::from_millis(500));
        type_in("\r");
        let waited = ready && wait(20, &|| told().contains("\tNotification\t") || told().contains("\tPermissionRequest\t"));
        let asked = told();
        type_in("\r");
        let finished = waited && wait(20, &|| told().lines().any(|line| line.contains("\tStop\t")));
        let has_process = events.join(format!("{session}.{PROCESS_KIND}")).exists();
        end_closed_sessions(&events);
        let early = told().contains("\tSessionEnd");
        let _ = child.kill();
        let _ = child.wait();
        std::thread::sleep(Duration::from_millis(500));
        end_closed_sessions(&events);
        let all = told();
        println!("ready {ready}\n--- when asked\n{asked}\n--- all\n{all}");
        let shown = screen.lock().unwrap().clone();
        let tail: String = shown.chars().rev().take(6000).collect::<Vec<_>>().into_iter().rev().collect();
        println!("--- screen\n{tail}");
        let _ = std::fs::remove_dir_all(&base);
        assert!(waited, "it never showed as waiting");
        assert!(finished, "it didn't go on");
        assert!(has_process && !early, "its process {has_process}, ended early {early}");
        assert!(all.lines().next_back().unwrap().contains("\tSessionEnd"));
    }

    #[test]
    fn a_closed_agy_ends_only_its_own_session() {
        let dir = std::env::temp_dir().join(format!("termo-agy-end-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // This process is running, and isn't agy.
        let pid = std::process::id().to_string();
        for (session, line) in [("mine", "antigravity\tStop\t\tc1\t/w\n"), ("other", "claude\tStop\t\tc2\t/w\n")] {
            std::fs::write(dir.join(format!("{session}.jsonl")), line).unwrap();
            std::fs::write(dir.join(format!("{session}.agy-pid")), &pid).unwrap();
        }
        end_closed_sessions(&dir);
        let events = |session: &str| std::fs::read_to_string(dir.join(format!("{session}.jsonl"))).unwrap();
        let (mine, other) = (events("mine"), events("other"));
        let left = dir.join("mine.agy-pid").exists();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(mine.lines().next_back().unwrap().starts_with("antigravity\tSessionEnd"), "{mine}");
        assert_eq!(other.lines().count(), 1);
        assert!(!left);
    }

    #[test]
    fn an_approval_shows_from_the_status_line_and_once() {
        let state = |pending: bool, state: &str| json!({ "tool_confirmation_pending": pending, "agent_state": state });
        assert_eq!(wait_change(false, &state(true, "tool_use")), Wait::Began);
        assert_eq!(wait_change(true, &state(true, "tool_use")), Wait::Unchanged);
        assert_eq!(wait_change(true, &state(false, "working")), Wait::Ended);
        assert_eq!(wait_change(true, &json!({ "agent_state": "idle" })), Wait::Unchanged);
        assert_eq!(wait_change(false, &json!({ "agent_state": "working" })), Wait::Unchanged);
    }

    #[test]
    fn reads_the_status_line_agy_documents() {
        let sample = json!({
            "cwd": "/home/user/my-project", "conversation_id": "1234", "version": "1.6.7",
            "model": { "id": "gemini-4-neon-medium", "display_name": "Gemini Neon (Medium)" },
            "workspace": { "project_dir": "/home/user/my-project" },
            "context_window": { "context_window_size": 1048576, "used_percentage": 14.24,
                "current_usage": { "input_tokens": 63382, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 20857 } },
            "quota": {
                "gemini-weekly": { "remaining_fraction": 0.9378, "reset_in_seconds": 560580 },
                "gemini-5h": { "remaining_fraction": 0.5, "reset_in_seconds": 60 },
                "3p-weekly": { "remaining_fraction": 0.1, "reset_in_seconds": 60 }
            },
            "cost": { "total_usd": 0.4213 }
        });
        let snapshot = snapshot_from(&sample, 1000);
        assert_eq!(snapshot.tool.as_deref(), Some("antigravity"));
        assert_eq!(snapshot.cost_usd, Some(0.4213));
        assert_eq!(snapshot.context_tokens, Some(84239.0));
        let windows: Vec<_> =
            snapshot.plan_windows.iter().map(|w| (w.percentage, w.window_minutes, w.resets_at)).collect();
        assert_eq!(windows, [(50.0, Some(300), Some(1060)), (6.2, Some(10080), Some(561580))]);
    }

    #[test]
    fn the_users_status_line_comes_back_as_it_was() {
        let theirs = json!({ "model": "x", "statusLine": { "type": "command", "command": "~/line.sh --a \"b c\"", "padding": 1 } });
        let theirs = theirs.as_object().unwrap().clone();
        let ours = with_status_line(theirs.clone(), exe());
        assert!(current_command(&ours).unwrap().contains("--statusline antigravity "));
        // Again (another build): it isn't wrapped twice.
        let again = with_status_line(ours, Path::new("/elsewhere/termo"));
        assert_eq!(without_status_line(again), theirs);

        let none = json!({ "model": "x" }).as_object().unwrap().clone();
        let ours = with_status_line(none.clone(), exe());
        assert_eq!(ours["statusLine"]["stack_with_default"], true);
        assert_eq!(without_status_line(ours), none);
    }
}
