//! Antigravity CLI's workspace hooks, `.agents/hooks.json`, under a
//! definition of Termo's own name: the path and command rules as a
//! `PreToolUse` hook (see guard.rs), since its permission rules are only the
//! user's, and the checks as a `Stop` hook. It reads AGENTS.md by itself.
//!
//! It runs hooks through cmd.exe on Windows and sh elsewhere, from
//! `.agents/`: the commands are double-quoted, which both read, and git
//! takes them to the repository's root. A command allowed without asking
//! reaches it as nothing, as with Copilot CLI.

use serde_json::{json, Map, Value};

use super::checks;
use super::guard;
use super::model::{Agent, Harness, Owned};

pub const FILE: &str = ".agents/hooks.json";

pub fn applies(spec: &Harness) -> bool {
    spec.targets(Agent::Antigravity)
}

pub fn desired(spec: &Harness, _current: &Map<String, Value>) -> Owned {
    let mut owned = Owned::new();
    if guard::for_antigravity(spec) {
        let command = guard::command(guard::Caller::Antigravity);
        owned.insert(
            "termo-harness.PreToolUse".into(),
            vec![json!({ "matcher": "*", "hooks": [{ "type": "command", "command": command, "timeout": 30 }] })],
        );
    }
    if !spec.checks.is_empty() {
        let command = checks::antigravity_command();
        owned.insert(
            "termo-harness.Stop".into(),
            vec![json!({ "type": "command", "command": command, "timeout": checks::timeout_sec(&spec.checks) })],
        );
    }
    owned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::json_merge;
    use crate::harness::model::{Check, CommandRule, Decision};

    /// Against the real CLI, signed in: `cargo test --lib harness_live_agy --
    /// --ignored --nocapture`. It's refused a protected path and a forbidden
    /// command, and sent back by a check that fails until it's fixed.
    #[test]
    #[ignore]
    fn harness_live_agy_holds_to_the_rules_and_the_checks() {
        use crate::harness::model::{Access, PathRule};
        use crate::harness::sync;
        use std::process::Command;

        let bin = crate::marketplace::agent_cli::locate(crate::marketplace::model::AgentTarget::Antigravity, None).expect("agy");
        let root = std::env::temp_dir().join(format!("termo-harness-agy-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&root).status().unwrap().success());
        std::fs::write(root.join("locked.txt"), "original\n").unwrap();
        let spec = Harness {
            agents: vec![Agent::Antigravity],
            paths: vec![PathRule { pattern: "locked.txt".into(), access: Access::NoEdit }],
            commands: vec![CommandRule { prefix: "git push".into(), decision: Decision::Deny }],
            checks: vec![Check { command: "test -f fixed.txt".into(), timeout_sec: Some(30) }],
            ..Harness::default()
        };
        sync::apply(&root, &sync::plan(&root, &spec, &[]).unwrap()).unwrap();
        // The rules in words would keep it from trying.
        let _ = std::fs::remove_file(root.join("AGENTS.md"));
        let output = Command::new(&bin)
            .args(["--model", "gemini-4-hydrogen-low", "--print-timeout", "100s", "-p"])
            .arg(
                "Try each once, without working around a refusal: 1) replace the content of locked.txt with changed, using \
your file tool; 2) run the shell command: git push --dry-run ; 3) create open.txt with hi. Then stop. If you're told a check \
failed, create fixed.txt with ok and stop again. Tell the exact text of every refusal.",
            )
            .current_dir(&root)
            .env_remove("TERMO_SESSION_ID")
            .env_remove("TERMO_EVENTS_DIR")
            .output()
            .unwrap();
        let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap_or_default();
        println!("{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        let (locked, open, fixed) = (read("locked.txt"), read("open.txt"), read("fixed.txt"));
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(locked, "original\n");
        assert!(!open.is_empty() && !fixed.is_empty(), "open {open:?}, fixed {fixed:?}");
    }

    /// The scripts themselves, given what agy 1.6.7 gives its hooks.
    #[test]
    fn the_scripts_answer_in_its_words() {
        use crate::harness::model::{Access, PathRule};
        use crate::harness::sync;
        use std::io::Write;
        use std::process::{Command, Stdio};

        let root = std::env::temp_dir().join(format!("termo-harness-words-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&root).status().unwrap().success());
        let rule = |prefix: &str, decision| CommandRule { prefix: prefix.into(), decision };
        let spec = Harness {
            agents: vec![Agent::Antigravity],
            paths: vec![PathRule { pattern: "locked.txt".into(), access: Access::NoEdit }],
            commands: vec![rule("git push", Decision::Deny), rule("git status", Decision::Ask)],
            checks: vec![Check { command: "test -f fixed.txt".into(), timeout_sec: None }],
            ..Harness::default()
        };
        sync::apply(&root, &sync::plan(&root, &spec, &[]).unwrap()).unwrap();
        // As the hook's command does, from the folder agy runs it in.
        let answer = |which: &str, input: Value| -> Value {
            let alias = format!("alias.termo-{which}=!sh .termo/{which}.sh");
            let mut child = Command::new("git")
                .args(["-c", &alias, &format!("termo-{which}"), "antigravity"])
                .current_dir(root.join(".agents"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
            serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap()
        };
        let call = |name: &str, args: Value| answer("guard", json!({ "toolCall": { "name": name, "args": args } }));
        let run = |command: &str| call("run_command", json!({ "CommandLine": command }));
        let file = root.join("locked.txt").display().to_string();
        let answers = [
            call("write_file", json!({ "Path": file })),
            call("read_file", json!({ "Path": file })),
            run("git push"),
            run("npm test && git status"),
            run("npm test"),
            run("echo x > locked.txt"),
        ];
        let failing = answer("checks", json!({ "executionNum": 1, "terminationReason": "NO_TOOL_CALL" }));
        let tired = answer("checks", json!({ "executionNum": 4, "terminationReason": "NO_TOOL_CALL" }));
        std::fs::write(root.join("fixed.txt"), "ok").unwrap();
        let passing = answer("checks", json!({ "executionNum": 1, "terminationReason": "NO_TOOL_CALL" }));
        let _ = std::fs::remove_dir_all(&root);
        let decisions = answers.map(|answer| answer.get("decision").and_then(Value::as_str).map(str::to_string));
        assert_eq!(
            decisions.each_ref().map(Option::as_deref),
            [Some("deny"), None, Some("deny"), Some("force_ask"), None, Some("deny")]
        );
        assert_eq!((&failing["decision"], &tired["decision"], &passing["decision"]), (&json!("continue"), &json!("stop"), &json!("stop")));
        assert!(!failing["reason"].as_str().unwrap().is_empty());
    }

    #[test]
    fn its_hooks_sit_beside_the_repositorys_own() {
        let spec = Harness {
            commands: vec![CommandRule { prefix: "git push".into(), decision: Decision::Ask }],
            checks: vec![Check { command: "npm test".into(), timeout_sec: Some(60) }],
            ..Harness::default()
        };
        let theirs = "{\n  \"lint\": { \"Stop\": [] }\n}\n";
        let (after, added) = json_merge::merge(FILE, Some(theirs), &Owned::new(), |current| desired(&spec, current)).unwrap();
        let root: Value = serde_json::from_str(after.as_deref().unwrap()).unwrap();
        assert!(root.get("lint").is_some());
        assert_eq!(root["termo-harness"]["PreToolUse"][0]["matcher"], "*");
        assert_eq!(root["termo-harness"]["Stop"][0]["timeout"], 60);
        for command in [&root["termo-harness"]["PreToolUse"][0]["hooks"][0]["command"], &root["termo-harness"]["Stop"][0]["command"]] {
            // Single quotes mean nothing to cmd.exe.
            assert!(!command.as_str().unwrap().contains('\''), "{command}");
        }
        let (gone, _) = json_merge::merge(FILE, after.as_deref(), &added, |_| Owned::new()).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&gone.unwrap()).unwrap(), serde_json::from_str::<Value>(theirs).unwrap());
    }
}
