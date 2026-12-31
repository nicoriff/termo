//! Translates Claude Code / Codex lifecycle hook events into Modo IA
//! session statuses. Both tools run `termo --agent-hook` (see
//! agent_hooks.rs) on each event, which appends one line per event to
//! `<TERMO_EVENTS_DIR>/<TERMO_SESSION_ID>.jsonl`:
//!
//! `<tool>\t<event>\t<detail>\t<agent session id>\t<cwd>`
//!
//! where `detail` is Claude's `notification_type` for Notification events,
//! the subagent's id for an event a Codex subagent fired (see
//! [`TurnTracker`]) and empty otherwise, and the last two come from the hook
//! payload's common fields — they're what lets Modo IA list the session later and resume it
//! (see agent_sessions.rs). Everything else in the payload is dropped by the
//! hook, so large payloads (tool results) never touch the file. Lines written
//! by older builds have only the first three fields and still parse.
//!
//! An event with something to tell the user (what it asks permission for,
//! the last thing the agent said) is preceded by a line of its own,
//!
//! `<tool>\tNote\t<text>`
//!
//! which is what the notification shows. A line apart rather than one more
//! field, so a build from before notes skips it as an event it doesn't know
//! instead of reading it into the cwd.

use std::collections::HashSet;

use serde::Serialize;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Running,
    Awaiting,
    Error,
    Finished,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct AgentUpdate {
    pub tool: String,
    /// `None` means the agent session ended and the tab's status clears.
    pub status: Option<AgentStatus>,
    /// The agent's own session id, when the hook reported one. Named apart
    /// from the PTY id the event payload already carries as `sessionId`.
    #[serde(rename = "agentSessionId")]
    pub agent_session_id: Option<String>,
    #[serde(rename = "agentCwd")]
    pub agent_cwd: Option<String>,
    /// What the event has to tell the user, from the note line before it.
    pub note: Option<String>,
    /// The hook event as the agent named it: what [`TurnTracker`] goes by.
    #[serde(skip)]
    pub event: String,
    /// The subagent that fired the event, when one did (Codex only).
    #[serde(skip)]
    pub subagent: Option<String>,
}

/// The event name of a note line (see the module's docs).
pub const NOTE: &str = "Note";

/// The text of a note line, if `line` is one.
pub fn parse_note(line: &str) -> Option<String> {
    let mut parts = line.trim_end_matches(['\r', '\n']).splitn(3, '\t');
    let (_tool, event, text) = (parts.next()?, parts.next()?, parts.next()?);
    (event == NOTE && !text.is_empty()).then(|| text.to_owned())
}

/// Notification types that mean the agent is blocked on the user: Claude
/// Code's, and Gemini CLI's one (a tool waiting for approval).
const NEEDS_USER: &[&str] = &[
    "permission_prompt",
    "agent_needs_input",
    "elicitation_dialog",
    "elicitation_url_dialog",
    "ToolPermission",
];

pub fn parse_line(line: &str) -> Option<AgentUpdate> {
    let mut parts = line.trim_end_matches(['\r', '\n']).splitn(5, '\t');
    let tool = parts.next()?;
    let event = parts.next()?;
    let detail = parts.next().unwrap_or("");
    let optional = |value: Option<&str>| value.filter(|text| !text.is_empty()).map(str::to_owned);
    let agent_session_id = optional(parts.next());
    let agent_cwd = optional(parts.next());
    if !matches!(tool, "claude" | "codex" | "gemini" | "copilot" | "grok" | "opencode" | "antigravity") {
        return None;
    }
    let status = match event {
        // Gemini CLI: AfterAgent ends a turn as Stop does.
        "SessionStart" | "Interrupt" | "Stop" | "AfterAgent" => Some(AgentStatus::Finished),
        "UserPromptSubmit" | "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => Some(AgentStatus::Running),
        // Codex's subagents. One ending is the console's end only when
        // nothing else is left working: TurnTracker decides.
        "SubagentStart" => Some(AgentStatus::Running),
        "SubagentStop" => Some(AgentStatus::Finished),
        "BeforeAgent" | "BeforeTool" | "AfterTool" => Some(AgentStatus::Running),
        // Antigravity CLI: each call to the model, the first of a turn included.
        "PreInvocation" => Some(AgentStatus::Running),
        "PermissionRequest" => Some(AgentStatus::Awaiting),
        "Notification" if NEEDS_USER.contains(&detail) => Some(AgentStatus::Awaiting),
        "StopFailure" => Some(AgentStatus::Error),
        // Copilot CLI's camelCase names.
        "sessionStart" | "agentStop" => Some(AgentStatus::Finished),
        "userPromptSubmitted" | "preToolUse" | "postToolUse" | "postToolUseFailure" => Some(AgentStatus::Running),
        "permissionRequest" => Some(AgentStatus::Awaiting),
        "errorOccurred" => Some(AgentStatus::Error),
        "SessionEnd" | "sessionEnd" => None,
        _ => return None,
    };
    // Only a Notification's detail is a notification type; Codex and
    // Antigravity CLI put the subagent that fired the event there.
    let subagent = (matches!(tool, "codex" | "antigravity") && event != "Notification" && !detail.is_empty()).then(|| detail.to_owned());
    Some(AgentUpdate {
        tool: tool.to_string(),
        status,
        agent_session_id,
        agent_cwd,
        note: None,
        event: event.to_string(),
        subagent,
    })
}

/// What is still working in a console, so its status follows all of it and
/// not only the last event.
///
/// Codex runs subagents whose hooks fire in the console that started them,
/// under the same session id. The main agent's turn can end (Stop) while a
/// subagent works on, and a subagent ends with SubagentStop, not Stop. Taken
/// one event at a time, the console read as done while a subagent worked,
/// and a subagent's end never read as done. Here the console is done only
/// once neither the main agent's turn nor any subagent is still open.
#[derive(Debug, Default)]
pub struct TurnTracker {
    main_turn: bool,
    subagents: HashSet<String>,
}

impl TurnTracker {
    /// `update`, with the status the console as a whole is in after it.
    pub fn apply(&mut self, mut update: AgentUpdate) -> AgentUpdate {
        match (update.event.as_str(), update.subagent.clone()) {
            // A new conversation, the user stopping everything, or the end:
            // a subagent that never reported its end mustn't outlive them.
            ("SessionStart" | "Interrupt" | "SessionEnd", _) => *self = Self::default(),
            ("SubagentStop", Some(id)) => {
                self.subagents.remove(&id);
            }
            (_, Some(id)) => {
                self.subagents.insert(id);
            }
            ("Stop", None) => self.main_turn = false,
            (_, None) => match update.status {
                Some(AgentStatus::Running | AgentStatus::Awaiting) => self.main_turn = true,
                // Another agent's own way of ending its turn.
                Some(AgentStatus::Finished) => self.main_turn = false,
                _ => {}
            },
        }
        let ends_a_turn = matches!(update.event.as_str(), "Stop" | "SubagentStop");
        if ends_a_turn && (self.main_turn || !self.subagents.is_empty()) {
            update.status = Some(AgentStatus::Running);
        }
        update
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(line: &str) -> Option<Option<AgentStatus>> {
        parse_line(line).map(|update| update.status)
    }

    #[test]
    fn maps_the_turn_lifecycle() {
        assert_eq!(status("claude\tUserPromptSubmit\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("claude\tPermissionRequest\t"), Some(Some(AgentStatus::Awaiting)));
        assert_eq!(status("claude\tPostToolUse\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("claude\tStop\t"), Some(Some(AgentStatus::Finished)));
        assert_eq!(status("claude\tStopFailure\t"), Some(Some(AgentStatus::Error)));
        assert_eq!(status("codex\tInterrupt\t"), Some(Some(AgentStatus::Finished)));
    }

    #[test]
    fn maps_gemini_clis_turn_lifecycle() {
        assert_eq!(status("gemini\tSessionStart\t"), Some(Some(AgentStatus::Finished)));
        assert_eq!(status("gemini\tBeforeAgent\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("gemini\tBeforeTool\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("gemini\tNotification\tToolPermission"), Some(Some(AgentStatus::Awaiting)));
        assert_eq!(status("gemini\tAfterTool\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("gemini\tAfterAgent\t"), Some(Some(AgentStatus::Finished)));
        assert_eq!(status("gemini\tSessionEnd\t"), Some(None));
        let update = parse_line("gemini\tBeforeAgent\t\tsess-1\tE:/proj").unwrap();
        assert_eq!(update.agent_session_id.as_deref(), Some("sess-1"));
        assert_eq!(update.agent_cwd.as_deref(), Some("E:/proj"));
    }

    #[test]
    fn maps_copilot_clis_turn_lifecycle() {
        assert_eq!(status("copilot\tsessionStart\t"), Some(Some(AgentStatus::Finished)));
        assert_eq!(status("copilot\tuserPromptSubmitted\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("copilot\tpreToolUse\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("copilot\tpermissionRequest\t"), Some(Some(AgentStatus::Awaiting)));
        assert_eq!(status("copilot\tpostToolUseFailure\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("copilot\tagentStop\t"), Some(Some(AgentStatus::Finished)));
        assert_eq!(status("copilot\terrorOccurred\t"), Some(Some(AgentStatus::Error)));
        assert_eq!(status("copilot\tsessionEnd\t"), Some(None));
        assert_eq!(status("copilot\tsomethingElse\t"), None);
    }

    #[test]
    fn only_blocking_notifications_mean_awaiting() {
        assert_eq!(status("claude\tNotification\tpermission_prompt"), Some(Some(AgentStatus::Awaiting)));
        assert_eq!(status("claude\tNotification\tidle_prompt"), None);
        assert_eq!(status("claude\tNotification\t"), None);
    }

    /// Grok takes Claude Code's event names.
    #[test]
    fn maps_groks_turn_lifecycle() {
        assert_eq!(status("grok\tSessionStart\t"), Some(Some(AgentStatus::Finished)));
        assert_eq!(status("grok\tUserPromptSubmit\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("grok\tPreToolUse\t"), Some(Some(AgentStatus::Running)));
        assert_eq!(status("grok\tNotification\tpermission_prompt"), Some(Some(AgentStatus::Awaiting)));
        assert_eq!(status("grok\tStop\t"), Some(Some(AgentStatus::Finished)));
        assert_eq!(status("grok\tStopFailure\t"), Some(Some(AgentStatus::Error)));
        assert_eq!(status("grok\tSessionEnd\t"), Some(None));
    }

    #[test]
    fn reads_the_session_id_and_cwd_when_present() {
        let update = parse_line("claude\tStop\t\tabc-123\tE:/Proyectos/Termini").unwrap();
        assert_eq!(update.agent_session_id.as_deref(), Some("abc-123"));
        assert_eq!(update.agent_cwd.as_deref(), Some("E:/Proyectos/Termini"));
    }

    #[test]
    fn lines_from_older_builds_still_parse() {
        let update = parse_line("claude\tStop\t").unwrap();
        assert_eq!(update.status, Some(AgentStatus::Finished));
        assert_eq!(update.agent_session_id, None);
        assert_eq!(update.agent_cwd, None);
    }

    #[test]
    fn a_note_line_is_told_from_an_event() {
        assert_eq!(parse_note("claude\tNote\tBash: npm run build").as_deref(), Some("Bash: npm run build"));
        assert_eq!(parse_note("claude\tNote\t"), None);
        assert_eq!(parse_note("claude\tStop\t"), None);
        // And an event's parser, an older build's included, skips it.
        assert_eq!(status("claude\tNote\tBash: npm run build"), None);
    }

    #[test]
    fn session_end_clears_the_status() {
        let update = parse_line("codex\tSessionEnd\t\n").unwrap();
        assert_eq!(update.tool, "codex");
        assert_eq!(update.status, None);
    }

    fn tracked(tracker: &mut TurnTracker, line: &str) -> Option<AgentStatus> {
        tracker.apply(parse_line(line).unwrap()).status
    }

    /// A Codex subagent's events name it in the detail field.
    #[test]
    fn a_codex_subagent_is_told_apart_from_the_main_agent() {
        let update = parse_line("codex\tPreToolUse\tagent-7\tconv-1\tE:/proj").unwrap();
        assert_eq!(update.subagent.as_deref(), Some("agent-7"));
        assert_eq!(update.agent_session_id.as_deref(), Some("conv-1"));
        assert_eq!(parse_line("codex\tPreToolUse\t\tconv-1\tE:/proj").unwrap().subagent, None);
        // A Notification's detail is a notification type, never a subagent.
        assert_eq!(parse_line("claude\tNotification\tpermission_prompt").unwrap().subagent, None);
    }

    /// As Codex 0.177 reported it: the main agent hands a task to a subagent
    /// and its own turn ends while the subagent works on.
    #[test]
    fn the_console_is_done_only_when_the_main_agent_and_every_subagent_are() {
        let mut tracker = TurnTracker::default();
        assert_eq!(tracked(&mut tracker, "codex\tUserPromptSubmit\t"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "codex\tSubagentStart\ta1"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "codex\tStop\t"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "codex\tPermissionRequest\ta1"), Some(AgentStatus::Awaiting));
        assert_eq!(tracked(&mut tracker, "codex\tPostToolUse\ta1"), Some(AgentStatus::Running));
        // Nothing else is left: the subagent's end is the console's.
        assert_eq!(tracked(&mut tracker, "codex\tSubagentStop\ta1"), Some(AgentStatus::Finished));
    }

    #[test]
    fn a_subagent_ending_while_the_main_agent_works_leaves_it_working() {
        let mut tracker = TurnTracker::default();
        tracked(&mut tracker, "codex\tUserPromptSubmit\t");
        tracked(&mut tracker, "codex\tSubagentStart\ta1");
        tracked(&mut tracker, "codex\tSubagentStart\ta2");
        assert_eq!(tracked(&mut tracker, "codex\tSubagentStop\ta1"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "codex\tSubagentStop\ta2"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "codex\tStop\t"), Some(AgentStatus::Finished));
    }

    /// A subagent that never reported its end mustn't keep the console
    /// working past the user stopping it, or into the next conversation.
    #[test]
    fn interrupting_or_a_new_session_forgets_the_subagents() {
        let mut tracker = TurnTracker::default();
        tracked(&mut tracker, "codex\tSubagentStart\ta1");
        assert_eq!(tracked(&mut tracker, "codex\tInterrupt\t"), Some(AgentStatus::Finished));
        tracked(&mut tracker, "codex\tUserPromptSubmit\t");
        assert_eq!(tracked(&mut tracker, "codex\tStop\t"), Some(AgentStatus::Finished));
    }

    /// Agents without subagents end their turns as before.
    #[test]
    fn other_agents_turns_are_unchanged() {
        let mut tracker = TurnTracker::default();
        assert_eq!(tracked(&mut tracker, "claude\tUserPromptSubmit\t"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "claude\tStop\t"), Some(AgentStatus::Finished));
        assert_eq!(tracked(&mut tracker, "gemini\tBeforeAgent\t"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "gemini\tAfterAgent\t"), Some(AgentStatus::Finished));
        assert_eq!(tracked(&mut tracker, "copilot\tuserPromptSubmitted\t"), Some(AgentStatus::Running));
        assert_eq!(tracked(&mut tracker, "copilot\tagentStop\t"), Some(AgentStatus::Finished));
    }

    #[test]
    fn ignores_unknown_tools_events_and_garbage() {
        assert_eq!(status("vim\tStop\t"), None);
        assert_eq!(status("claude\tPreCompact\t"), None);
        assert_eq!(status("garbage"), None);
        assert_eq!(status(""), None);
    }
}
