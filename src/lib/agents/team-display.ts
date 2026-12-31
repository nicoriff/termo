import type { AgentSpec, RunRecord } from "$lib/core/agents-client";
import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
import { themeStore } from "$lib/theme/theme-store.svelte";
import { agentsStore } from "./agents-store.svelte";
import { runSignal, stepSignal, type Signal, type Step } from "./team-activity";
import "./team-activity.css";

const colors = { working: "blue", waiting: "yellow", success: "green", failure: "red", idle: "brightBlack" } as const;

function display(signal: Signal, label: string) {
  const status = signal.waiting === "permission" ? t("agents.teams.waitingPermission")
    : signal.waiting === "question" ? t("agents.teams.attention") : label;
  return { ...signal, status, detail: signal.activity || status, color: themeStore.current.colors[colors[signal.tone]] };
}

export function runDisplay(run?: RunRecord) {
  const label = run ? t(("agents.run.status." + run.status) as MessageKey) : "";
  return display(runSignal(run, agentsStore.questions), label);
}

export function memberDisplay(agent: AgentSpec, run?: RunRecord) {
  if (run && (agent.enabled || run.status === "running")) return runDisplay(run);
  return display({ tone: "idle" }, t(agent.enabled ? "agents.state.never" : "agents.state.paused"));
}

export function stepDisplay(step: Step) {
  const latest = agentsStore.lastRun[step.agent];
  const signal = stepSignal(step, latest, agentsStore.questions);
  if (step.state === "running" && latest && latest.id === step.run && latest.status !== "running") {
    return runDisplay(latest);
  }
  return display(signal, step.state ? t(("agents.teams.flow." + step.state) as MessageKey) : step.task ?? "");
}

export type Display = ReturnType<typeof display>;
