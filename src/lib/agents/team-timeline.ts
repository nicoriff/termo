import type { RunRecord } from "$lib/core/agents-client";
import type { Strategy } from "./team-plan";

export interface FlowSummary {
  id: string;
  goal: string;
  strategy: Strategy;
  console: boolean;
  started: number;
  ended: number;
  paused: boolean;
  cancelled: boolean;
  spent: number;
  budget: number;
  guidance?: string[];
  lesson?: string;
  steps: {
    agent: string; state: string; run: string; deps: number[];
    task?: string; read?: boolean; phase?: string; result?: string;
    verdict?: string; attempts?: number; retryAt?: number;
  }[];
  result: string | null;
}

export function flowState(flow: FlowSummary) {
  if (flow.cancelled) return "cancelled";
  if (flow.ended) return "done";
  if (flow.paused) return "paused";
  if (flow.steps.some(s => s.state === "failed")) return "failed";
  if (flow.steps.some(s => s.state === "running")) return "running";
  if (flow.budget > 0 && flow.spent >= flow.budget) return "threshold";
  if (flow.steps.some(s => s.state === "held")) return "held";
  return "queued";
}

type Entry = { id: string; at: number } & (
  | { kind: "chat"; batch: RunRecord[] }
  | { kind: "mission"; root: RunRecord }
  | { kind: "flow"; flow: FlowSummary }
);

// The timeline is for display only. History sent to a member stays scoped to its channel.
export function teamTimeline(team: string, runs: RunRecord[], flows: FlowSummary[]): Entry[] {
  const items: Entry[] = flows.map(flow => ({ id: "flow-"+flow.id, at: flow.started, kind: "flow", flow }));
  const batches = new Map<string, RunRecord[]>();
  for (const run of new Map(runs.map(r => [r.id,r])).values()) {
    if (run.mission?.teamId === team) {
      items.push({id:"mission-"+run.id, at:run.startedAt, kind:"mission", root:run});
    } else if (run.chat?.teamId === team) {
      const group = batches.get(run.chat.batch) ?? [];
      group.push(run);
      batches.set(run.chat.batch, group);
    }
  }
  for (const [id,batch] of batches) {
    batch.sort((a,b) => a.startedAt-b.startedAt);
    items.push({ id:"chat-"+id, at:batch[0].startedAt, kind:"chat", batch });
  }
  return items.sort((a,b) => a.at-b.at);
}
