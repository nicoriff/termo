import { describe, expect, it } from "vitest";
import { activeEdge, followStep, runSignal, stepSignal, type Step } from "./team-activity";

const run = { agentId: "a", id: "2", status: "running", activity: "Reading files" } as const;
const question = { agentId: "a", runId: "2", state: "pending" } as const;
const folder = { path: "folder", reason: "Read", agentName: "A", engine: "claude", teamId: "t" } as const;
const stage: Step = { agent: "a", state: "running", run: "2", deps: [] };

describe("team diagrams", () => {
  it("distinguishes an active tool, a question and a folder request even before the run event", () => {
    expect(stepSignal(stage, run, [])).toEqual({ tone: "working", activity: run.activity });
    expect(runSignal(run, [question])).toEqual({ tone: "waiting", waiting: "question" });
    expect(stepSignal(stage, undefined, [question, { ...question, folder }]))
      .toEqual({ tone: "waiting", waiting: "permission" });
    expect(runSignal(run, [{ ...question, state: "answered" }]).tone).toBe("working");
  });

  it("never reuses a later run or a question for the wrong stage", () => {
    expect(stepSignal({ ...stage, run: "1" }, run, [question])).toEqual({ tone: "working", activity: "" });
    expect(stepSignal({ ...stage, agent: "b" }, run, [question])).toEqual({ tone: "working", activity: "" });
    expect(stepSignal({ ...stage, state: "done" }, run, [question])).toEqual({ tone: "success" });
    expect(stepSignal({ ...stage, state: "queued" }, run, [question])).toEqual({ tone: "idle" });
    expect(stepSignal({ ...stage, state: "held" }, run, [])).toEqual({ tone: "waiting" });
  });

  it("clears the busy state on completion before the next flow refresh", () => {
    for (const [status, tone] of [["success", "success"], ["timedOut", "failure"], ["error", "failure"], ["stopped", "idle"]] as const) {
      expect(stepSignal(stage, { ...run, status }, [question])).toEqual({ tone });
    }
  });

  it("follows a request, then resumes tracking parallel work", () => {
    const done = runSignal({ ...run, status: "success" }, []);
    const active = runSignal(run, []);
    expect(followStep([done, active, runSignal(run, [question])])).toBe(2);
    expect(followStep([{ tone: "waiting" }, active, runSignal(run, [question])])).toBe(2);
    expect(followStep([done, active, done])).toBe(1);
    expect(followStep([done, done, done])).toBe(2);
  });

  it("animates only the edge carrying a real delegation or follow-up", () => {
    const link = { conversationId: "m", parentAgentId: "lead", parentRunId: "1", path: ["lead"], rehearsal: false };
    const child = { ...run, link, trigger: "agent" } as const;
    const edge = { from: "lead", to: "a", kind: "asks" } as const;
    expect(activeEdge(edge, child)).toBe(true);
    expect(activeEdge(edge, { ...child, trigger: "message" })).toBe(true);
    expect(activeEdge(edge, { ...child, status: "success" })).toBe(false);
    expect(activeEdge(edge, { ...child, link: null })).toBe(false);
    expect(activeEdge({ ...edge, from: "other" }, child)).toBe(false);
    expect(activeEdge({ ...edge, kind: "after" }, child)).toBe(false);
    expect(activeEdge({ ...edge, kind: "after" }, { ...child, trigger: "chain" })).toBe(true);
  });
});
