import type { AgentAutonomy, AgentSchedule, AgentSpec, Project, RunRecord } from "$lib/core/agents-client";
import type { MessageKey } from "$lib/i18n/translate";
import type { AgentTone } from "./agent-spec";

export function newProject(id: string): Project {
  return {
    id,
    name: "",
    icon: "📁",
    goal: "",
    workDir: "",
    isolated: false,
    entryAgentId: "",
    limits: { maxRunsPerDay: 0 },
    orchestrationId: "",
    createdAt: 0,
    updatedAt: 0,
  };
}

/** Whether consoles can reach a member of a shared team, or why not. Same
 * rule as `Shared::lets` in console_bridge.rs. */
export function memberConsoleAccess(team: Project, member: AgentSpec): "available" | "paused" | "runsCommands" {
  if (!member.enabled) return "paused";
  const own = member.collaboration.fromConsoles && member.collaboration.consolesMayRun;
  return member.autonomy === "run" && !team.consolesMayRun && !own ? "runsCommands" : "available";
}

export const PROJECT_ICONS = ["📁", "🧪", "🔀", "🔎", "🧰", "📰", "🚀", "🛡️", "📦", "🧠"];

/** One word for a whole group in the sidebar: busy if any agent runs, in
 * trouble if any last run failed, paused if every agent is. */
export function projectTone(agents: AgentSpec[], lastRun: Record<string, RunRecord | undefined>): AgentTone {
  if (agents.length === 0) return "idle";
  if (agents.some((agent) => lastRun[agent.id]?.status === "running")) return "running";
  const failed = (status: RunRecord["status"] | undefined) => status === "error" || status === "timedOut";
  if (agents.some((agent) => failed(lastRun[agent.id]?.status))) return "error";
  if (agents.every((agent) => !agent.enabled)) return "paused";
  if (agents.some((agent) => lastRun[agent.id]?.status === "success")) return "success";
  return "idle";
}

/** How many times a day a schedule runs. */
export function scheduleRunsPerDay(schedule: AgentSchedule | null): number {
  if (!schedule) return 0;
  if (schedule.kind === "interval") return 1440 / Math.max(1, schedule.minutes);
  return schedule.weekdays.length === 0 ? 1 : schedule.weekdays.length / 7;
}

/** A rough count of runs a day from the agents' schedules and the chains
 * they set off (as if every run ended well). What agents ask each other
 * can't be known beforehand, so it isn't counted. */
export function estimatedRunsPerDay(agents: AgentSpec[]): number {
  const own = new Map(agents.map((agent) => [agent.id, scheduleRunsPerDay(agent.triggers.schedule)]));
  const total = new Map<string, number>();
  const runsOf = (agent: AgentSpec, seen: string[]): number => {
    if (total.has(agent.id)) return total.get(agent.id)!;
    if (seen.includes(agent.id)) return 0;
    const leaderId = agent.triggers.after?.agentId;
    const leader = agents.find((candidate) => candidate.id === leaderId);
    const runs = (own.get(agent.id) ?? 0) + (leader ? runsOf(leader, [...seen, agent.id]) : 0);
    total.set(agent.id, runs);
    return runs;
  };
  const sum = agents.reduce((acc, agent) => acc + runsOf(agent, []), 0);
  return Math.round(sum * 10) / 10;
}

const RANK: Record<AgentAutonomy, number> = { read: 0, edit: 1, run: 2 };

export interface ProjectWarning {
  key: MessageKey;
  params?: Record<string, string>;
  /** Something to look at before turning it on, rather than a note. */
  serious: boolean;
}

/** What deserves a look before turning a project on. */
export function projectWarnings(project: Project, agents: AgentSpec[]): ProjectWarning[] {
  const warnings: ProjectWarning[] = [];
  const named = (id: string) => agents.find((agent) => agent.id === id);
  const askedBySomeone = (id: string) => agents.some((agent) => agent.collaboration.contacts.includes(id));
  for (const agent of agents) {
    const stronger = agent.collaboration.contacts
      .map(named)
      .filter((other): other is AgentSpec => Boolean(other) && RANK[other!.autonomy] > RANK[agent.autonomy]);
    if (stronger.length > 0 && agent.collaboration.allowEscalation) {
      warnings.push({
        key: "agents.projects.warnings.escalation",
        params: { agent: agent.name, names: stronger.map((other) => other.name).join(", ") },
        serious: true,
      });
    }
    const outside = Boolean(
      agent.triggers.git || agent.triggers.webhook || agent.triggers.after || agent.tools.web || askedBySomeone(agent.id),
    );
    if (agent.autonomy === "run" && outside) {
      warnings.push({ key: "agents.projects.warnings.runsCommands", params: { agent: agent.name }, serious: true });
    }
  }
  if (agents.length > 0) {
    const entry = named(project.entryAgentId);
    if (!entry) {
      warnings.push({ key: "agents.projects.warnings.noEntry", serious: false });
    } else {
      const triggers = entry.triggers;
      if (!triggers.schedule && !triggers.watch && !triggers.git && !triggers.webhook && !triggers.after) {
        warnings.push({ key: "agents.projects.warnings.entryManual", params: { agent: entry.name }, serious: false });
      }
    }
  }
  if (project.isolated && project.limits.maxRunsPerDay === 0 && agents.length > 1) {
    warnings.push({ key: "agents.projects.warnings.noLimit", serious: false });
  }
  return warnings;
}

/** A team's daily cap on automatic runs, until someone changes it. */
export const DEFAULT_DAILY_RUNS = 30;

/** A cap as typed: a whole number from 1, or nothing. */
export function dailyRuns(typed: number | null | undefined): number | null {
  const runs = Math.floor(typed ?? 0);
  return runs >= 1 && runs <= 1_000_000 ? runs : null;
}

export interface GraphNode {
  agent: AgentSpec;
  x: number;
  y: number;
}

export interface GraphEdge {
  from: string;
  to: string;
  /** "after": `to` runs when `from` finishes; "asks": `from` can ask `to`. */
  kind: "after" | "asks";
}

export const GRAPH = { nodeWidth: 150, nodeHeight: 46, columnGap: 70, rowGap: 22, looseGap: 44, loosePerRow: 3 };

/** Lays the team out in columns: the entry agent first, then each agent one
 * column right of whoever sets it off (the one it follows, or one that can
 * ask it). Agents connected to no one go in rows of their own underneath
 * (starting at `looseTop`), so they don't read as hanging from the entry. */
export function layoutGraph(
  agents: AgentSpec[],
  entryId: string,
  size = GRAPH,
): { nodes: GraphNode[]; edges: GraphEdge[]; width: number; height: number; looseTop: number | null } {
  const ids = new Set(agents.map((agent) => agent.id));
  const edges: GraphEdge[] = [];
  for (const agent of agents) {
    const leader = agent.triggers.after?.agentId;
    if (leader && ids.has(leader) && leader !== agent.id) edges.push({ from: leader, to: agent.id, kind: "after" });
    for (const contact of agent.collaboration.contacts) {
      if (ids.has(contact) && contact !== agent.id) edges.push({ from: agent.id, to: contact, kind: "asks" });
    }
  }
  const linked = new Set(edges.flatMap((edge) => [edge.from, edge.to]));
  if (ids.has(entryId)) linked.add(entryId);
  const team = agents.filter((agent) => linked.has(agent.id));
  const loose = agents.filter((agent) => !linked.has(agent.id));

  const column = new Map<string, number>();
  const starts = [entryId, ...team.map((agent) => agent.id)].filter((id) => linked.has(id));
  for (const start of starts) {
    if (column.has(start)) continue;
    column.set(start, 0);
    const queue = [start];
    while (queue.length > 0) {
      const current = queue.shift()!;
      for (const edge of edges.filter((candidate) => candidate.from === current)) {
        if (!column.has(edge.to)) {
          column.set(edge.to, column.get(current)! + 1);
          queue.push(edge.to);
        }
      }
    }
  }
  const rows = new Map<number, number>();
  const nodes: GraphNode[] = team.map((agent) => {
    const col = column.get(agent.id) ?? 0;
    const row = rows.get(col) ?? 0;
    rows.set(col, row + 1);
    return {
      agent,
      x: col * (size.nodeWidth + size.columnGap),
      y: row * (size.nodeHeight + size.rowGap),
    };
  });
  const columns = Math.max(1, ...[...column.values()].map((col) => col + 1));
  const maxRows = Math.max(1, ...rows.values());
  let width = team.length > 0 ? columns * size.nodeWidth + (columns - 1) * size.columnGap : 0;
  let height = team.length > 0 ? maxRows * size.nodeHeight + (maxRows - 1) * size.rowGap : 0;

  const looseTop = loose.length === 0 ? null : team.length > 0 ? height + size.looseGap : 0;
  if (looseTop !== null) {
    const perRow = Math.max(columns, size.loosePerRow);
    loose.forEach((agent, index) => {
      nodes.push({
        agent,
        x: (index % perRow) * (size.nodeWidth + size.rowGap),
        y: looseTop + Math.floor(index / perRow) * (size.nodeHeight + size.rowGap),
      });
    });
    const across = Math.min(loose.length, perRow);
    const down = Math.ceil(loose.length / perRow);
    width = Math.max(width, across * size.nodeWidth + (across - 1) * size.rowGap);
    height = looseTop + down * size.nodeHeight + (down - 1) * size.rowGap;
  }
  return { nodes, edges, width, height, looseTop };
}

/** A connection's line, drawn so it never runs through a node: between
 * columns side by side it crosses the gap, to the left when it goes back;
 * down the same column it bows out to the right; and over a column in
 * between it goes along the gap under its row. Two agents that reach each
 * other (`mutual`) get a line each, one above the other. */
export function edgePath(
  from: { x: number; y: number },
  to: { x: number; y: number },
  mutual: boolean,
  size = GRAPH,
): string {
  const way = Math.sign(to.x - from.x);
  const apart = mutual ? (way >= 0 ? -8 : 8) : 0;
  const y1 = from.y + size.nodeHeight / 2 + apart;
  const y2 = to.y + size.nodeHeight / 2 + apart;
  if (way === 0) {
    const x = from.x + size.nodeWidth;
    return `M${x},${y1} C${x + 34},${y1} ${x + 38},${y2} ${x + 4},${y2}`;
  }
  const x1 = way > 0 ? from.x + size.nodeWidth : from.x;
  const x2 = way > 0 ? to.x - 4 : to.x + size.nodeWidth + 4;
  const step = size.nodeWidth + size.columnGap;
  if (Math.abs(to.x - from.x) <= step) {
    const bend = (x2 - x1) / 2;
    return `M${x1},${y1} C${x1 + bend},${y1} ${x2 - bend},${y2} ${x2},${y2}`;
  }
  const turn = (way * size.columnGap) / 2;
  const under = from.y + size.nodeHeight + size.rowGap / 2;
  return (
    `M${x1},${y1} C${x1 + turn},${y1} ${x1},${under} ${x1 + turn},${under} ` +
    `L${x2 - turn},${under} C${x2},${under} ${x2 - turn},${y2} ${x2},${y2}`
  );
}

/** The agents of each project, and the ones in none (under ""), in the
 * order they come. */
export function groupByProject(agents: AgentSpec[], projects: Project[]): Map<string, AgentSpec[]> {
  const known = new Set(projects.map((project) => project.id));
  const groups = new Map<string, AgentSpec[]>(projects.map((project) => [project.id, []]));
  groups.set("", []);
  for (const agent of agents) {
    const key = known.has(agent.projectId) ? agent.projectId : "";
    groups.get(key)!.push(agent);
  }
  return groups;
}
