import type { RunRecord } from "$lib/core/agents-client";

export interface MissionNode {
  run: RunRecord;
  children: MissionNode[];
}

/** A member can run several times. Link executions by run ID, never by agent. */
export function missionTree(selected: RunRecord | undefined, history: RunRecord[], live: RunRecord[]) {
  if (!selected?.mission) return null;
  const nodes = new Map<string, MissionNode>();
  for (const run of [selected, ...history, ...live]) {
    if (run.id !== selected.id && run.link?.conversationId !== selected.id) continue;
    const saved = nodes.get(run.id)?.run;
    if (saved && saved.status !== "running" && run.status === "running") continue;
    nodes.set(run.id, { run, children: [] });
  }
  const root = nodes.get(selected.id)!;
  for (const node of [...nodes.values()].sort((a, b) => a.run.startedAt - b.run.startedAt)) {
    if (node !== root && node.run.link) {
      nodes.get(node.run.link.parentRunId)?.children.push(node);
    }
  }
  let count = 0;
  let active = 0;
  function visit(node: MissionNode) {
    count++;
    if (node.run.status === "running") active++;
    node.children.forEach(visit);
  }
  visit(root);
  return { root, count, active };
}
