//! One task list per swarm run. Only the entry can publish a plan. Direct
//! followers claim work atomically on the process hosting the MCP server.
use super::{projects, spec::is_valid_id, team::Session};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    title: String,
    agent_id: Option<String>,
    result: Option<String>,
}

fn path(root: &Path, entry: &str, id: &str) -> Option<PathBuf> {
    (is_valid_id(entry) && is_valid_id(id))
        .then(|| root.join(entry).join("runs").join(format!("{id}.swarm")))
}

pub fn read(root: &Path, entry: &str, id: &str) -> Vec<Task> {
    path(root, entry, id)
        .and_then(|file| fs::read(file).ok())
        .and_then(|raw| serde_json::from_slice(&raw).ok())
        .unwrap_or_default()
}

fn role(root: &Path, session: &Session) -> Option<bool> {
    if session.rehearsal || !session.caller.collaboration.board {
        return None;
    }
    let team = projects::get_in(root, &session.caller.project_id)?;
    if !team.isolated
        || !team.swarm
        || !team.orchestration_id.is_empty()
        || !team.kanban_id.is_empty()
        || session.path.first()? != &team.entry_agent_id
    {
        return None;
    }
    match session.path.len() {
        1 => Some(true),
        2 if session.caller.triggers.after.as_ref()?.agent_id == team.entry_agent_id => Some(false),
        _ => None,
    }
}

pub fn tools(root: &Path, session: &Session) -> Vec<Value> {
    match role(root, session) {
        Some(true) => vec![
            json!({"name":"swarm_plan","description":"Publish 1 to 40 distinct independent tasks for this run, once. Each item must include its context.",
            "inputSchema":{"type":"object","properties":{"tasks":{"type":"array","items":{"type":"string","maxLength":1200},"minItems":1,"maxItems":40}},"required":["tasks"]}}),
        ],
        Some(false) => vec![
            json!({"name":"swarm_claim","description":"Claim the next available task or return the current unfinished task. Null means no work available.",
                "inputSchema":{"type":"object","properties":{}}}),
            json!({"name":"swarm_finish","description":"Submit a result for your current task, then call swarm_claim again.",
                "inputSchema":{"type":"object","properties":{"result":{"type":"string","maxLength":4000}},"required":["result"]}}),
        ],
        None => vec![],
    }
}

fn update(
    tasks: &mut Vec<Task>,
    planner: bool,
    member: &str,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        "swarm_plan" if planner && tasks.is_empty() => {
            let items = args["tasks"]
                .as_array()
                .filter(|v| (1..=40).contains(&v.len()))
                .ok_or("Expected 1 to 40 tasks")?;
            let mut plan: Vec<Task> = Vec::new();
            for item in items {
                let title = item.as_str().unwrap_or("").trim();
                if title.is_empty()
                    || title.chars().count() > 1200
                    || plan.iter().any(|t| t.title == title)
                {
                    return Err("Provide unique, nonempty tasks of at most 1200 characters".into());
                }
                plan.push(Task {
                    title: title.into(),
                    agent_id: None,
                    result: None,
                });
            }
            *tasks = plan;
            Ok(json!(tasks.len()))
        }
        "swarm_claim" if !planner => {
            let current = tasks
                .iter()
                .position(|t| t.agent_id.as_deref() == Some(member) && t.result.is_none());
            let Some(index) = current.or_else(|| tasks.iter().position(|t| t.agent_id.is_none()))
            else {
                return Ok(Value::Null);
            };
            tasks[index].agent_id = Some(member.into());
            Ok(json!(tasks[index]))
        }
        "swarm_finish" if !planner => {
            let result = args["result"].as_str().unwrap_or("").trim();
            if result.is_empty() || result.chars().count() > 4000 {
                return Err("Expected 1 to 4000 characters".into());
            }
            let task = tasks
                .iter_mut()
                .find(|t| t.agent_id.as_deref() == Some(member) && t.result.is_none())
                .ok_or("Claim a task first")?;
            task.result = Some(result.into());
            Ok(json!(true))
        }
        _ => Err("Unavailable action for this swarm or plan already published".into()),
    }
}

pub fn call(root: &Path, session: &Session, name: &str, args: &Value) -> Result<String, String> {
    let planner = role(root, session).ok_or("No swarm for this run")?;
    let file = path(root, &session.path[0], &session.conversation_id).ok_or("Invalid swarm")?;
    let _guard = LOCK.lock().unwrap();
    let mut tasks: Vec<Task> = match fs::read(&file) {
        Ok(raw) => serde_json::from_slice(&raw).map_err(|e| e.to_string())?,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && planner => vec![],
        Err(err) => return Err(err.to_string()),
    };
    let answer = update(&mut tasks, planner, &session.caller.id, name, args)?;
    write_tasks(&file, &tasks)?;
    Ok(answer.to_string())
}

// A worker that stops between claim and finish must not strand its task.
pub fn release(root: &Path, run: &super::store::RunRecord) {
    let Some(link) = &run.link else { return };
    if link.path.len() != 1 {
        return;
    }
    let Some(file) = path(root, &link.path[0], &link.conversation_id) else {
        return;
    };
    let _guard = LOCK.lock().unwrap();
    let mut tasks = read(root, &link.path[0], &link.conversation_id);
    if let Some(task) = tasks
        .iter_mut()
        .find(|task| task.agent_id.as_deref() == Some(&run.agent_id) && task.result.is_none())
    {
        task.agent_id = None;
        let _ = write_tasks(&file, &tasks);
    }
}

fn write_tasks(file: &Path, tasks: &[Task]) -> Result<(), String> {
    fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("swarm.tmp");
    fs::write(&tmp, json!(tasks).to_string())
        .and_then(|_| fs::rename(tmp, file))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workers_only_finish_their_own_claim_and_can_take_more() {
        let mut tasks = vec![];
        let plan = json!({"tasks":["a","b","c"]});
        assert!(update(&mut tasks, false, "w", "swarm_plan", &plan).is_err());
        update(&mut tasks, true, "p", "swarm_plan", &plan).unwrap();
        assert!(update(&mut tasks, true, "p", "swarm_plan", &plan).is_err());
        let claim = |tasks: &mut Vec<Task>, id| {
            update(tasks, false, id, "swarm_claim", &Value::Null).unwrap()
        };
        assert_eq!(claim(&mut tasks, "x")["title"], "a");
        assert_eq!(claim(&mut tasks, "x")["title"], "a");
        assert_eq!(claim(&mut tasks, "y")["title"], "b");
        assert!(update(
            &mut tasks,
            false,
            "z",
            "swarm_finish",
            &json!({"result":"oops"})
        )
        .is_err());
        update(
            &mut tasks,
            false,
            "x",
            "swarm_finish",
            &json!({"result":"ok"}),
        )
        .unwrap();
        assert_eq!(claim(&mut tasks, "x")["title"], "c");
        assert!(claim(&mut tasks, "z").is_null());
    }
}
