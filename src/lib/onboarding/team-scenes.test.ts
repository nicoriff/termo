import { describe, expect, it } from "vitest";
import { TEAM_KINDS, TEAM_MEMBERS, TEAM_MODES, YOU, teamFrames, teamLayout, teamLinks } from "./team-scenes";

const doing = (frame: ReturnType<typeof teamFrames>[number]) =>
  frame.members.flatMap((state, member) => (state.tone === "working" ? [`${member}:${state.does}`] : []));

describe("the setup's teams demo", () => {
  it("ends every story with something said to the user and nobody at work", () => {
    for (const kind of TEAM_KINDS) {
      for (const mode of TEAM_MODES) {
        const last = teamFrames(kind, mode).at(-1)!;
        expect(last.wires, `${kind} ${mode}`).toEqual([{ from: expect.any(Number), to: YOU }]);
        expect(doing(last)).toEqual([]);
      }
    }
  });

  it("asks one member and leaves the others alone", () => {
    const frames = teamFrames("orchestrator", "question", 2);
    expect(doing(frames[1])).toEqual(["2:answer"]);
    expect(frames[2].chat.at(-1)).toEqual({ from: 2, says: "answer" });
  });

  it("shows the plan before anything runs", () => {
    const frames = teamFrames("orchestrator", "coordinate");
    expect(frames[1].chat.at(-1)).toEqual({ from: null, says: "plan", steps: 4 });
    expect(doing(frames[1])).toEqual([]);
    expect(frames.slice(2, 5).map(doing)).toEqual([["0:plan"], ["1:work", "2:work"], ["0:synthesize"]]);
  });

  it("tells each kind the way its flow really runs", () => {
    const waves = (kind: (typeof TEAM_KINDS)[number]) => teamFrames(kind, "coordinate").slice(2, -1).map(doing);
    expect(waves("pipeline")).toEqual([["0:work"], ["1:work"], ["2:work"]]);
    expect(waves("competition")).toEqual([["1:propose", "2:propose"], ["0:judge"]]);
    expect(waves("council").at(-1)).toEqual(["0:tally"]);
    expect(waves("debate")[1]).toEqual(["0:argue", "1:argue", "2:argue"]);
    expect(waves("swarm")[0]).toHaveLength(4);
  });

  it("lets a delegated lead stop to ask and go on", () => {
    const frames = teamFrames("orchestrator", "delegate");
    expect(frames[1].members[0].tone).toBe("waiting");
    expect(frames[2].chat.at(-1)).toEqual({ from: YOU, says: "reply" });
    expect(doing(frames[3])).toEqual(["1:work", "2:work"]);
  });

  it("has a place for every member and links between them", () => {
    for (const kind of TEAM_KINDS) {
      const spots = teamLayout(kind);
      expect(spots).toHaveLength(TEAM_MEMBERS[kind].members.length);
      expect(new Set(spots.map((spot) => `${spot.x},${spot.y}`)).size).toBe(spots.length);
      expect(teamLinks(kind).length).toBeGreaterThan(0);
    }
  });
});
