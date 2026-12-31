import type { RunQuestion, RunRecord } from "$lib/core/agents-client";
import type { GraphEdge } from "./project-spec";
import type { Stage } from "./team-plan";

export type Step = Pick<Stage, "agent" | "run" | "state" | "phase" | "deps"> & { task?: string };
type Run = Pick<RunRecord, "id" | "agentId" | "status" | "activity">;
type Question = Pick<RunQuestion, "agentId" | "runId" | "state" | "folder">;
type Tone = "working" | "waiting" | "success" | "failure" | "idle";

export interface Signal {
  tone: Tone;
  activity?: string;
  waiting?: "permission" | "question";
}

export function runSignal(run: Run | undefined, questions: Question[]): Signal {
  if (!run || run.status === "stopped") return { tone: "idle" };
  if (run.status === "success") return { tone: "success" };
  if (run.status !== "running") return { tone: "failure" };
  const pending = questions.filter(q => q.state === "pending" && q.agentId === run.agentId && q.runId === run.id);
  if (pending.length) {
    return { tone: "waiting", waiting: pending.some(q => q.folder) ? "permission" : "question" };
  }
  return { tone: "working", activity: run.activity?.trim() };
}

// One agent can appear in several stages, including a retry. Never borrow
// activity or a pending question from another run of the same agent.
export function stepSignal(step: Step, latest: Run | undefined, questions: Question[]): Signal {
  switch (step.state) {
    case "held": return { tone: "waiting" };
    case "done": return { tone: "success" };
    case "failed": return { tone: "failure" };
    case "starting": return { tone: "working" };
    case "running":
      if (latest && latest.id === step.run && latest.agentId === step.agent) {
        return runSignal(latest, questions);
      }
      // The flow snapshot and the live run arrive independently.
      return runSignal({ id: step.run ?? "", agentId: step.agent, status: "running", activity: "" }, questions);
    default: return { tone: "idle" };
  }
}

export function followStep(signals: Signal[]): number {
  const question = signals.findIndex(s => s.waiting);
  if (question >= 0) return question;
  for (const tone of ["waiting", "working", "failure", "idle"]) {
    const index = signals.findIndex(s => s.tone === tone);
    if (index >= 0) return index;
  }
  return signals.length - 1;
}

// Overview edges describe possible contacts. Only animate a real handoff.
export function activeEdge(edge: GraphEdge, run: Pick<RunRecord, "agentId" | "link" | "trigger" | "status"> | undefined) {
  if (run?.status !== "running" || run.agentId !== edge.to || run.link?.parentAgentId !== edge.from) return false;
  return edge.kind === "after" ? run.trigger === "chain" : run.trigger === "agent" || run.trigger === "message";
}
