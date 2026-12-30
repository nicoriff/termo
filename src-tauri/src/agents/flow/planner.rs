//! Shared by the team conversation and console tools. Planning never starts a CLI.
use super::super::team_chat;
use super::*;
use crate::i18n::{tr, Msg};

pub(super) const STRATEGIES: [&str; 9] = [
    "adaptive",
    "auto",
    "orchestrator",
    "pipeline",
    "swarm",
    "peers",
    "competition",
    "debate",
    "council",
];

fn choose(requested: &str, goal: &str, write: bool) -> Result<&'static str, String> {
    let explicit = STRATEGIES
        .into_iter()
        .find(|k| *k == requested)
        .ok_or(INVALID)?;
    if explicit != "auto" {
        return Ok(explicit);
    }
    if write {
        return Ok("orchestrator");
    }
    for (kind, keywords) in [
        ("debate", &["debat", "refut", "contraargument"][..]),
        (
            "competition",
            &["compar", "winner", "mejor opción", "compet"],
        ),
        ("council", &["consens", "vote", "votación"]),
        ("peers", &["revis", "review", "audit"]),
        ("swarm", &["paral", "batch", "lote"]),
        ("pipeline", &["etapa", "then", "después", "paso a paso"]),
    ] {
        if keywords.iter().any(|word| goal.contains(word)) {
            return Ok(kind);
        }
    }
    Ok("orchestrator")
}

pub(super) fn qa_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("quality assurance")
        || lower.contains("control de calidad")
        || lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w, "qa" | "tester" | "testing"))
}

fn build(kind: &str, members: &[&AgentSpec], write: bool, rounds: usize) -> Vec<Stage> {
    let lead = members[0];
    let mut steps = vec![];
    let mut add = |a: &AgentSpec, task: String, deps: Vec<usize>, execute: bool| {
        let index = steps.len();
        steps.push(Stage {
            agent: a.id.clone(),
            task,
            deps,
            read: !(execute && write && a.autonomy != Autonomy::Read),
            ..Default::default()
        });
        index
    };
    if members.len() == 1 || kind == "pipeline" {
        for (i, m) in members.iter().enumerate() {
            add(
                m,
                tr(Msg::TeamStepWork),
                i.checked_sub(1).into_iter().collect(),
                true,
            );
        }
    } else if kind == "orchestrator" {
        let mut reports = vec![add(lead, tr(Msg::TeamStepPlan), vec![], false)];
        for m in &members[1..] {
            // Serialize writers in the same checkout, but allow parallel research.
            let deps = if write { reports.clone() } else { vec![0] };
            reports.push(add(m, tr(Msg::TeamStepWork), deps, true));
        }
        add(lead, tr(Msg::TeamStepSynthesize), reports, false);
    } else if kind == "swarm" {
        let reports = members
            .iter()
            .enumerate()
            .map(|(i, m)| {
                add(
                    m,
                    format!("{} {}/{}", tr(Msg::TeamStepSlice), i + 1, members.len()),
                    vec![],
                    false,
                )
            })
            .collect();
        add(lead, tr(Msg::TeamStepSynthesize), reports, false);
    } else {
        let voters = if kind == "competition" && members.len() > 2 {
            &members[1..]
        } else {
            members
        };
        let mut reports: Vec<_> = voters
            .iter()
            .map(|m| add(m, tr(Msg::TeamStepPropose), vec![], false))
            .collect();
        if kind == "peers" {
            reports = voters
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    add(
                        m,
                        tr(Msg::TeamStepReview),
                        vec![reports[i], reports[(i + 1) % reports.len()]],
                        false,
                    )
                })
                .collect();
        }
        if kind == "debate" {
            for _ in 1..rounds {
                reports = voters
                    .iter()
                    .map(|m| add(m, tr(Msg::TeamStepArgue), reports.clone(), false))
                    .collect();
            }
        }
        if kind == "council" {
            reports = voters
                .iter()
                .map(|m| add(m, tr(Msg::TeamStepVote), reports.clone(), false))
                .collect();
        }
        let final_task = match kind {
            "competition" => Msg::TeamStepJudge,
            "council" => Msg::TeamStepTally,
            _ => Msg::TeamStepSynthesize,
        };
        add(lead, tr(final_task), reports, false);
    }
    steps
}

pub(super) fn plan(root: &Path, id: &str, v: &Value, console: bool) -> Result<Plan, String> {
    let team = projects::get_in(root, id).ok_or("team")?;
    let all = projects::agents_of(root, id);
    let mut members: Vec<_> = all.iter().filter(|m| m.enabled).collect();
    members.sort_by_key(|m| (m.id != team.entry_agent_id, m.name.to_lowercase(), &m.id));
    if members.is_empty() {
        return Err("member".into());
    }
    if console {
        if !members.iter().any(|m| m.id == team.entry_agent_id) {
            return Err(tr(Msg::TeamUnavailable));
        }
        for m in &members {
            team_chat::authorize_member(root, id, m)?;
        }
    }
    let goal = v["objective"].as_str().unwrap_or("").trim();
    if goal.is_empty() || goal.chars().count() > 8000 {
        return Err(tr(Msg::TeamMessageInvalid));
    }
    let lower = goal.to_lowercase();
    let write = match v["access"].as_str().unwrap_or("read") {
        "read" => false,
        "team" => true,
        _ => return Err(INVALID.into()),
    };
    let mut strategy = choose(v["strategy"].as_str().unwrap_or("auto"), &lower, write)?;
    if strategy == "adaptive" {
        return adaptive::seed(v, goal, &members, &all, write, console);
    }
    let reviewer = v["reviewer"].as_str().unwrap_or_default();
    let qa = if !reviewer.is_empty() {
        Some(
            members
                .iter()
                .position(|m| m.id == reviewer)
                .ok_or("member")?,
        )
    } else if qa_name(goal) {
        Some(
            members
                .iter()
                .position(|m| qa_name(&m.name))
                .ok_or("reviewer")?,
        )
    } else {
        None
    };
    let last = qa.map(|i| members.remove(i));
    if members.is_empty() {
        return Err("reviewer".into());
    }
    if write && !matches!(strategy, "pipeline" | "orchestrator") {
        return Err("access".into());
    }
    if members.len() == 1 {
        strategy = "pipeline";
    }
    // When the lead is the only editor, make it an implementer too.
    if write
        && strategy == "orchestrator"
        && members[1..].iter().all(|m| m.autonomy == Autonomy::Read)
    {
        strategy = "pipeline";
    }
    if write && members.iter().all(|m| m.autonomy == Autonomy::Read) {
        return Err("access".into());
    }
    let mut stages = build(strategy, &members, write, 2);
    if let Some(qa) = last {
        stages.push(Stage {
            agent: qa.id.clone(),
            task: tr(Msg::TeamStepVerify),
            deps: (0..stages.len()).collect(),
            read: true,
            ..Default::default()
        });
    }
    let mut p = Plan {
        goal: goal.into(),
        strategy: strategy.into(),
        stages,
        budget: v["budget"].as_f64().unwrap_or_default(),
        ..Default::default()
    };
    validate(&mut p, &all)?;
    Ok(p)
}
