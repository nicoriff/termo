import { describe, expect, it } from "vitest";
import type { AgentSpec, RunRecord } from "$lib/core/agents-client";
import { missionTree } from "./mission-tree";
import { newAgentSpec } from "./agent-spec";
import {
  dailyRuns,
  edgePath,
  estimatedRunsPerDay,
  groupByProject,
  GRAPH,
  layoutGraph,
  memberConsoleAccess,
  newProject,
  projectTone,
  projectWarnings,
  scheduleRunsPerDay,
} from "./project-spec";

function agent(id: string, changes: (spec: AgentSpec) => void = () => {}): AgentSpec {
  const spec = newAgentSpec(id);
  spec.name = id.toUpperCase();
  changes(spec);
  return spec;
}

function run(status: RunRecord["status"]): RunRecord {
  return {
    id: "r",
    agentId: "a",
    trigger: "manual",
    status,
    startedAt: 0,
    endedAt: null,
    summary: "",
    activity: "",
    costUsd: null,
    link: null,
    rehearsal: false,
  };
}

describe("mission flow", () => {
  const root = { ...run("success"), mission: { teamId: "team", objective: "review" } };
  const child = (id: string, startedAt: number, parentRunId = root.id): RunRecord => ({
    ...run("running"), id, startedAt, agentId: "peer", trigger: "agent",
    link: { conversationId: root.id, parentRunId, parentAgentId: "a", path: ["a"], rehearsal: false },
  });

  it("keeps repeated consultations distinct, ordered and scoped to one mission", () => {
    const one = child("one", 1);
    const two = child("two", 2);
    const other = child("other", 3);
    other.link!.conversationId = "unrelated";
    const flow = missionTree(root, [two, one], [other, { ...one, status: "success" }])!;
    expect(flow.root.children.map((node) => node.run.id)).toEqual(["one", "two"]);
    expect(flow.count).toBe(3);
    expect(flow.active).toBe(1);
  });

  it("shows a nested handoff and never reopens completed work from stale events", () => {
    const one = child("one", 1);
    const two = child("two", 2, "one");
    const flow = missionTree(root, [{ ...one, status: "success" }, two], [one])!;
    expect(flow.root.children[0].children[0].run.id).toBe("two");
    expect(flow.active).toBe(1);
    expect(missionTree(undefined, [one], [])).toBeNull();
  });
});

describe("projectTone", () => {
  it("says running before failing before paused", () => {
    const a = agent("a");
    const b = agent("b", (spec) => (spec.enabled = false));
    expect(projectTone([a, b], { a: run("running"), b: run("error") })).toBe("running");
    expect(projectTone([a, b], { a: run("success"), b: run("timedOut") })).toBe("error");
    expect(projectTone([b], {})).toBe("paused");
    expect(projectTone([a], { a: run("success") })).toBe("success");
    expect(projectTone([], {})).toBe("idle");
  });
});

describe("estimatedRunsPerDay", () => {
  it("counts schedules and the chains they set off", () => {
    expect(scheduleRunsPerDay({ kind: "interval", minutes: 60 })).toBe(24);
    expect(scheduleRunsPerDay({ kind: "daily", at: "09:00", weekdays: [] })).toBe(1);
    const lead = agent("a", (spec) => (spec.triggers.schedule = { kind: "interval", minutes: 120 }));
    const next = agent("b", (spec) => (spec.triggers.after = { agentId: "a", on: "success" }));
    const last = agent("c", (spec) => (spec.triggers.after = { agentId: "b", on: "any" }));
    expect(estimatedRunsPerDay([lead, next, last])).toBe(36);
  });

  it("survives a loop", () => {
    const a = agent("a", (spec) => (spec.triggers.after = { agentId: "b", on: "any" }));
    const b = agent("b", (spec) => (spec.triggers.after = { agentId: "a", on: "any" }));
    expect(estimatedRunsPerDay([a, b])).toBe(0);
  });
});

describe("projectWarnings", () => {
  it("points at escalations, commands on outside text and a missing entry", () => {
    const reviewer = agent("r", (spec) => {
      spec.collaboration.contacts = ["t"];
      spec.collaboration.allowEscalation = true;
    });
    const tester = agent("t", (spec) => (spec.autonomy = "run"));
    const project = { ...newProject("p"), isolated: true };
    const keys = projectWarnings(project, [reviewer, tester]).map((warning) => warning.key);
    expect(keys).toEqual([
      "agents.projects.warnings.escalation",
      "agents.projects.warnings.runsCommands",
      "agents.projects.warnings.noEntry",
      "agents.projects.warnings.noLimit",
    ]);
    const settled = { ...project, entryAgentId: "r", limits: { maxRunsPerDay: 10 } };
    expect(projectWarnings(settled, [reviewer, tester]).map((warning) => warning.key)).toContain(
      "agents.projects.warnings.entryManual",
    );
  });

  it("has nothing to say about an empty folder", () => {
    expect(projectWarnings(newProject("p"), [])).toEqual([]);
  });
});

describe("dailyRuns", () => {
  it("never takes an empty field, 0 or less for a cap", () => {
    expect([null, undefined, NaN, 0, -3, 0.5, 1, 12.7].map(dailyRuns)).toEqual([null, null, null, null, null, null, 1, 12]);
  });
});

describe("layoutGraph", () => {
  it("puts each agent one column right of whoever sets it off", () => {
    const a = agent("a", (spec) => (spec.collaboration.contacts = ["b"]));
    const b = agent("b");
    const c = agent("c", (spec) => (spec.triggers.after = { agentId: "a", on: "success" }));
    const loose = agent("d");
    const { nodes, edges, looseTop } = layoutGraph([a, b, c, loose], "a");
    const at = (id: string) => nodes.find((node) => node.agent.id === id)!;
    expect(at("a").x).toBe(0);
    expect(at("b").x).toBe(at("c").x);
    expect(at("b").x).toBeGreaterThan(0);
    // The one connected to nobody goes under the team, not in its columns.
    expect(looseTop).toBeGreaterThan(Math.max(at("b").y, at("c").y));
    expect(at("d").y).toBe(looseTop);
    expect(edges).toEqual([
      { from: "a", to: "b", kind: "asks" },
      { from: "a", to: "c", kind: "after" },
    ]);
  });

  it("lays agents made by hand side by side, apart from the entry", () => {
    const { nodes, looseTop } = layoutGraph([agent("a"), agent("b"), agent("c")], "a");
    const at = (id: string) => nodes.find((node) => node.agent.id === id)!;
    expect(at("a")).toMatchObject({ x: 0, y: 0 });
    expect(at("b").y).toBe(looseTop);
    expect(at("c").y).toBe(looseTop);
    expect(at("c").x).toBeGreaterThan(at("b").x);
  });

  it("has no loose row when everyone is connected", () => {
    const b = agent("b", (spec) => (spec.triggers.after = { agentId: "a", on: "success" }));
    expect(layoutGraph([agent("a"), b], "a").looseTop).toBeNull();
  });
});

describe("edgePath", () => {
  const at = (column: number, row: number) => ({
    x: column * (GRAPH.nodeWidth + GRAPH.columnGap),
    y: row * (GRAPH.nodeHeight + GRAPH.rowGap),
  });

  /** Points along the path: its lines and curves, walked. */
  function walk(path: string): [number, number][] {
    const points: [number, number][] = [];
    let last: [number, number] = [0, 0];
    for (const [, command, rest] of path.matchAll(/([MCL])([^MCL]+)/g)) {
      const p = rest.trim().split(/\s+/).map((pair) => pair.split(",").map(Number) as [number, number]);
      if (command !== "M") {
        const [a, b, c, d] = command === "C" ? [last, ...p] : [last, last, p[0], p[0]];
        for (let i = 0; i <= 50; i++) {
          const [t, u] = [i / 50, 1 - i / 50];
          const mix = (k: 0 | 1) => u ** 3 * a[k] + 3 * u * u * t * b[k] + 3 * u * t * t * c[k] + t ** 3 * d[k];
          points.push([mix(0), mix(1)]);
        }
      }
      last = p[p.length - 1];
    }
    return points;
  }

  it("never runs through a node, whichever way it goes", () => {
    const cells = [0, 1, 2, 3].flatMap((column) => [0, 1, 2].map((row) => at(column, row)));
    for (const from of cells) {
      for (const to of cells.filter((cell) => cell !== from)) {
        for (const mutual of [false, true]) {
          const through = walk(edgePath(from, to, mutual)).filter(([x, y]) =>
            cells.some((n) => x > n.x + 1 && x < n.x + GRAPH.nodeWidth - 1 && y > n.y + 1 && y < n.y + GRAPH.nodeHeight - 1),
          );
          expect(through, `${JSON.stringify(from)} to ${JSON.stringify(to)}`).toEqual([]);
        }
      }
    }
  });

  it("gives two agents that reach each other a line each", () => {
    const there = walk(edgePath(at(0, 0), at(1, 0), true));
    const back = walk(edgePath(at(1, 0), at(0, 0), true));
    expect(Math.min(...back.map(([, y]) => y)) - Math.max(...there.map(([, y]) => y))).toBeGreaterThan(10);
  });
});

describe("groupByProject", () => {
  it("keeps agents of unknown projects with the loose ones", () => {
    const groups = groupByProject(
      [agent("a", (spec) => (spec.projectId = "p")), agent("b", (spec) => (spec.projectId = "gone")), agent("c")],
      [newProject("p"), newProject("empty")],
    );
    expect(groups.get("p")!.map((spec) => spec.id)).toEqual(["a"]);
    expect(groups.get("empty")).toEqual([]);
    expect(groups.get("")!.map((spec) => spec.id)).toEqual(["b", "c"]);
  });
});

describe("memberConsoleAccess", () => {
  const team = { ...newProject("t"), isolated: true, consoleMissions: true };
  const member = (autonomy: "read" | "run", enabled = true) => ({ ...newAgentSpec("a"), autonomy, enabled });

  it("needs nothing from a member that is on", () => {
    expect(memberConsoleAccess(team, member("read"))).toBe("available");
    expect(memberConsoleAccess(team, member("read", false))).toBe("paused");
  });

  it("asks the team once for those that run commands", () => {
    expect(memberConsoleAccess(team, member("run"))).toBe("runsCommands");
    expect(memberConsoleAccess({ ...team, consolesMayRun: true }, member("run"))).toBe("available");
  });
});
