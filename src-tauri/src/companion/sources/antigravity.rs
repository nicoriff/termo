//! Antigravity CLI's sessions, a folder each:
//! `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl`.
//! A line per step:
//!
//! - `USER_INPUT`: a prompt, inside `<USER_REQUEST>`, with what the CLI adds
//!   to it (the time, a change of model) after.
//! - `PLANNER_RESPONSE`: a response, with its `model`, its tokens and its
//!   `tool_calls`. Cached tokens are apart from `input_tokens`; thinking is
//!   inside `output_tokens`.
//! - anything else of the model's (`GENERIC`…): what a tool gave back.
//!
//! The folder a session worked in isn't there: `history.jsonl`, the CLI's
//! list of what was typed in it, has it by conversation.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{excerpt, jsonl, millis, modified_millis, SessionFile, PROMPT_KEPT};
use crate::companion::{Coverage, Request, SessionUsage, Tokens, Turn};

const TOOL: &str = "antigravity";

#[derive(Deserialize)]
struct Step {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    source: String,
    created_at: Option<String>,
    #[serde(default)]
    content: String,
    model: Option<String>,
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cache_read_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    tool_calls: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Typed {
    workspace: Option<String>,
    conversation_id: Option<String>,
}

fn data_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join(".gemini").join("antigravity-cli"))
}

fn transcript(data: &Path, session_id: &str) -> PathBuf {
    data.join("brain").join(session_id).join(".system_generated").join("logs").join("transcript.jsonl")
}

/// The sessions changed since `since` (Unix milliseconds).
pub fn list(since: i64) -> Vec<SessionFile> {
    data_dir().map(|dir| list_in(&dir, since)).unwrap_or_default()
}

fn list_in(data: &Path, since: i64) -> Vec<SessionFile> {
    std::fs::read_dir(data.join("brain"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let session_id = entry.file_name().into_string().ok()?;
            let path = transcript(data, &session_id);
            let meta = path.metadata().ok()?;
            let modified_at = modified_millis(&meta);
            (modified_at >= since).then(|| SessionFile { tool: TOOL.into(), session_id, modified_at, bytes: meta.len(), path })
        })
        .collect()
}

pub fn find(session_id: &str) -> Option<PathBuf> {
    // An id is a folder's name, never a way out of it.
    if session_id.is_empty() || !session_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    Some(transcript(&data_dir()?, session_id)).filter(|path| path.is_file())
}

/// What the user wrote, without what the CLI put around it.
fn prompt(content: &str) -> &str {
    content
        .split_once("<USER_REQUEST>")
        .map(|(_, rest)| rest.split_once("</USER_REQUEST>").map_or(rest, |(prompt, _)| prompt))
        .unwrap_or(content)
        .trim()
}

pub fn read(path: &Path) -> Option<SessionUsage> {
    // `<data>/brain/<id>/.system_generated/logs/transcript.jsonl`
    let folder = path.ancestors().nth(3)?;
    let session_id = folder.file_name()?.to_str()?.to_string();
    let cwd = folder.ancestors().nth(2).and_then(|data| {
        jsonl::<Typed>(&data.join("history.jsonl"))?
            .filter(|typed| typed.conversation_id.as_deref() == Some(&session_id))
            .find_map(|typed| typed.workspace)
    });
    let mut session = SessionUsage {
        tool: TOOL.into(),
        session_id,
        cwd,
        coverage: Coverage { tokens: true, cache: true, prompts: true, tools: true, subagents: false, priced: true },
        ..Default::default()
    };
    for step in jsonl::<Step>(path)? {
        let at = step.created_at.as_deref().map(millis).unwrap_or(0);
        if at > 0 {
            if session.started_at == 0 {
                session.started_at = at;
            }
            session.ended_at = session.ended_at.max(at);
        }
        if step.kind == "USER_INPUT" {
            let text = prompt(&step.content);
            session.turns.push(Turn {
                at,
                prompt_chars: text.chars().count() as u32,
                prompt: excerpt(text, PROMPT_KEPT),
                ..Default::default()
            });
            continue;
        }
        if step.source != "MODEL" {
            continue;
        }
        if session.turns.is_empty() {
            session.turns.push(Turn { at, automatic: true, ..Default::default() });
        }
        let turn = session.turns.last_mut().expect("just made sure of one");
        if step.kind != "PLANNER_RESPONSE" {
            turn.largest_result_chars = turn.largest_result_chars.max(step.content.chars().count() as u64);
            continue;
        }
        turn.tool_calls += step.tool_calls.len() as u32;
        if let Some(model) = step.model {
            turn.requests.push(Request {
                at,
                model,
                tokens: Tokens {
                    input: step.input_tokens,
                    cache_write: 0,
                    cache_read: step.cache_read_tokens,
                    output: step.output_tokens,
                },
                ..Default::default()
            });
        }
    }
    session.finish();
    Some(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// As agy 1.6.7 wrote a real session.
    #[test]
    fn a_transcript_reads_into_its_turns() {
        let id = "cd64eae9-f38b-4c89-a1d3-dea9894c9a41";
        let data = std::env::temp_dir().join(format!("termo-companion-{}", uuid::Uuid::new_v4()));
        let path = transcript(&data, id);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let steps = [
            json!({ "step_index": 0, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": "2026-12-31T13:35:32Z",
                "content": "<USER_REQUEST>\nRead nota.txt\n</USER_REQUEST>\n<ADDITIONAL_METADATA>\nThe time\n</ADDITIONAL_METADATA>" }),
            json!({ "step_index": 1, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-12-31T13:35:33Z",
                "model": "gemini-4-neon-high", "input_tokens": 12168, "cache_read_tokens": 0, "output_tokens": 113,
                "tool_calls": [{ "name": "read_file", "args": {} }] }),
            json!({ "step_index": 2, "source": "MODEL", "type": "GENERIC", "created_at": "2026-12-31T13:35:36Z", "content": "0123456789" }),
            json!({ "step_index": 3, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": "2026-12-31T13:35:37Z",
                "model": "gemini-4-neon-high", "input_tokens": 2343, "cache_read_tokens": 9970, "output_tokens": 32, "content": "hola" }),
        ];
        std::fs::write(&path, steps.map(|step| step.to_string()).join("\n")).unwrap();
        let typed = json!({ "display": "Read nota.txt", "workspace": "E:\\work", "conversationId": id });
        std::fs::write(data.join("history.jsonl"), typed.to_string()).unwrap();
        let found = list_in(&data, 0);
        let session = read(&path).unwrap();
        let _ = std::fs::remove_dir_all(data);

        assert_eq!((found.len(), found[0].session_id.as_str()), (1, id));
        assert_eq!((session.session_id.as_str(), session.cwd.as_deref()), (id, Some("E:\\work")));
        assert_eq!(session.turns.len(), 1);
        let turn = &session.turns[0];
        assert_eq!(turn.prompt, "Read nota.txt");
        assert_eq!((turn.request_count, turn.tool_calls, turn.largest_result_chars), (2, 1, 10));
        assert_eq!(turn.tokens, Tokens { input: 14_511, cache_write: 0, cache_read: 9_970, output: 145 });
        // Gemini 4 Neon's price, whatever the effort.
        assert!(session.cost_usd.is_some_and(|cost| (cost - 0.0472035).abs() < 1e-9), "{:?}", session.cost_usd);
    }

    #[test]
    fn an_id_never_leaves_the_folder() {
        assert_eq!(find("../../x"), None);
        assert_eq!(find(""), None);
    }
}
