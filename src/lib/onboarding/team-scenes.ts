/**
 * The storyboards behind the setup's teams demo: for each kind of team and
 * way of talking to it, who does what at each beat. The steps come from the
 * same function that plans the real flows, so the demo can't tell a
 * different story. Pure, so the component only draws.
 */
import type { ToolId } from "../ai-mode/pattern-table";
import { buildStages, type Assignment } from "../agents/team-plan";

export const TEAM_KINDS = ["orchestrator", "pipeline", "swarm", "debate", "competition", "council", "peers"] as const;
export type TeamKind = (typeof TEAM_KINDS)[number];

/** The composer's three ways, in its order. */
export const TEAM_MODES = ["question", "delegate", "coordinate"] as const;
export type TeamMode = (typeof TEAM_MODES)[number];

/** Each kind's members, the lead first, named as in the team templates
 * (`agents.projects.templates.<template>.agents.<member>.name`). */
export const TEAM_MEMBERS = {
  orchestrator: { template: "orchestrator", members: ["lead", "design", "qa"] },
  pipeline: { template: "prPipeline", members: ["reviewer", "tester", "documenter"] },
  swarm: { template: "swarm", members: ["plan", "logic", "data", "tests"] },
  debate: { template: "debate", members: ["arbiter", "proposal", "challenge"] },
  competition: { template: "tournament", members: ["judge", "minimal", "scalable"] },
  council: { template: "council", members: ["moderator", "architect", "critic"] },
  peers: { template: "peers", members: ["product", "engineering"] },
} as const satisfies Record<TeamKind, { template: string; members: readonly string[] }>;

/** A different engine each: a team can mix them. */
export const TEAM_ENGINES: readonly ToolId[] = ["claude", "codex", "antigravity", "opencode"];

/** The user, as one end of a wire. */
export const YOU = -1;

export type MemberTone = "idle" | "working" | "waiting" | "success";
export interface MemberState {
  tone: MemberTone;
  /** What it's on, or has next; null when nothing is planned for it. */
  does: Assignment | "answer" | null;
}

export type ChatLine =
  | { from: number; says: "ask" | "answer" | "goal" | "doubt" | "reply" | "result" }
  /** The plan shown before anything runs. */
  | { from: null; says: "plan"; steps: number };

export interface TeamFrame {
  members: MemberState[];
  /** What travels at this beat, from one member (or YOU) to another. */
  wires: { from: number; to: number }[];
  chat: ChatLine[];
}

interface Step {
  member: number;
  does: Assignment;
  deps: number[];
}

/** The steps of a team, in the waves they run in. */
function plan(strategy: TeamKind, count: number): { steps: Step[]; waves: number[][] } {
  const names = Array.from({ length: count }, (_, index) => String(index));
  const steps = buildStages(strategy, names, (does) => does).map((stage) => ({
    member: Number(stage.agent),
    // A swarm's share comes numbered after it.
    does: stage.task.split(" ")[0] as Assignment,
    deps: stage.deps,
  }));
  const waves: number[][] = [];
  const level: number[] = [];
  steps.forEach((step, index) => {
    level[index] = Math.max(-1, ...step.deps.map((dep) => level[dep])) + 1;
    (waves[level[index]] ??= []).push(index);
  });
  return { steps, waves };
}

/** Which members a team's work goes between, each pair once. */
export function teamLinks(kind: TeamKind): [number, number][] {
  const { steps } = plan(kind, TEAM_MEMBERS[kind].members.length);
  const links = new Map<string, [number, number]>();
  for (const step of steps) {
    for (const dep of step.deps) {
      const pair = [steps[dep].member, step.member].sort((a, b) => a - b) as [number, number];
      if (pair[0] !== pair[1]) links.set(pair.join(), pair);
    }
  }
  return [...links.values()];
}

export function teamFrames(kind: TeamKind, mode: TeamMode, asked = 0): TeamFrame[] {
  const count = TEAM_MEMBERS[kind].members.length;
  const idle = (): MemberState[] => Array.from({ length: count }, () => ({ tone: "idle", does: null }));

  if (mode === "question") {
    const only = (tone: MemberTone) => idle().map((state, at): MemberState => (at === asked ? { tone, does: "answer" } : state));
    const question: ChatLine = { from: YOU, says: "ask" };
    return [
      { members: idle(), wires: [], chat: [question] },
      { members: only("working"), wires: [{ from: YOU, to: asked }], chat: [question] },
      { members: only("success"), wires: [{ from: asked, to: YOU }], chat: [question, { from: asked, says: "answer" }] },
    ];
  }

  // On its own, the lead hands the work out as it sees fit; in a chain, each
  // one passes it on.
  const { steps, waves } = plan(mode === "coordinate" || kind === "pipeline" ? kind : "orchestrator", count);
  const frames: TeamFrame[] = [];
  let chat: ChatLine[] = [{ from: YOU, says: "goal" }];

  /** Everyone's state with the first `done` waves over and `running` on. */
  const members = (done: number, running: boolean): MemberState[] => {
    const states = idle();
    waves.forEach((wave, at) => {
      for (const index of wave) {
        const { member, does } = steps[index];
        if (at < done) states[member] = { tone: "success", does };
        else if (at === done && running) states[member] = { tone: "working", does };
        else if (states[member].tone === "idle" && !states[member].does && mode === "coordinate") states[member] = { tone: "idle", does };
      }
    });
    return states;
  };

  if (mode === "coordinate") {
    frames.push({ members: idle(), wires: [], chat });
    chat = [...chat, { from: null, says: "plan", steps: steps.length }];
    frames.push({ members: members(0, false), wires: [], chat });
  }
  waves.forEach((wave, at) => {
    const wires = new Map<string, { from: number; to: number }>();
    for (const index of wave) {
      const { member, deps } = steps[index];
      const from = deps.length ? deps.map((dep) => steps[dep].member) : [YOU];
      for (const sender of from) if (sender !== member) wires.set(`${sender}>${member}`, { from: sender, to: member });
    }
    frames.push({ members: members(at, true), wires: [...wires.values()], chat });
    // A member can stop to ask, and goes on with the answer.
    if (mode === "delegate" && at === 0) {
      const lead = steps[wave[0]].member;
      const hold = (tone: MemberTone) => members(0, true).map((state, who) => (who === lead ? { ...state, tone } : state));
      chat = [...chat, { from: lead, says: "doubt" }];
      frames.push({ members: hold("waiting"), wires: [{ from: lead, to: YOU }], chat });
      chat = [...chat, { from: YOU, says: "reply" }];
      frames.push({ members: hold("working"), wires: [{ from: YOU, to: lead }], chat });
    }
  });
  const last = steps[steps.length - 1].member;
  frames.push({ members: members(waves.length, false), wires: [{ from: last, to: YOU }], chat: [...chat, { from: last, says: "result" }] });
  return frames;
}

/** The diagram's size; the user is at the middle of its lower edge. */
export const GRAPH = { width: 400, height: 200 };

/** Where each member's card is centered. A chain goes along a line; in the
 * rest the lead is by the user, with the others behind it. */
export function teamLayout(kind: TeamKind): { x: number; y: number }[] {
  const count = TEAM_MEMBERS[kind].members.length;
  const along = (index: number, of: number) => (GRAPH.width * (2 * index + 1)) / (2 * of);
  if (kind === "pipeline" || kind === "peers") {
    return Array.from({ length: count }, (_, index) => ({ x: along(index, count), y: 74 }));
  }
  return Array.from({ length: count }, (_, index) =>
    index === 0 ? { x: GRAPH.width / 2, y: 146 } : { x: along(index - 1, count - 1), y: 34 },
  );
}

/** A wire's curve between two ends of the diagram. */
export function wirePath(kind: TeamKind, from: number, to: number): string {
  const spots = teamLayout(kind);
  const you = { x: GRAPH.width / 2, y: GRAPH.height };
  const [a, b] = [from, to].map((end) => (end === YOU ? you : spots[end]));
  const member = from === YOU ? to : from;
  let bend = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  if (from === YOU || to === YOU) {
    const spot = spots[member];
    // Around the lead's card when it's in between.
    if (spot.y < 100) bend = { x: spot.x === you.x && kind !== "pipeline" ? 330 : spot.x, y: 170 };
  } else if (a.y === b.y && Math.abs(a.x - b.x) > GRAPH.width / 2) {
    // Over the ones between them.
    bend = { x: bend.x, y: a.y + 70 };
  }
  return `M${a.x} ${a.y}Q${bend.x} ${bend.y} ${b.x} ${b.y}`;
}
