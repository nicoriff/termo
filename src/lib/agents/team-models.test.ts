import { describe, expect, it } from "vitest";
import type { AgentEngine, ModelOption } from "$lib/core/agents-client";
import { newAgentSpec } from "./agent-spec";
import { PROJECT_TEMPLATES } from "./project-templates";
import { inferSeats, modelFor, suggestFor, teamEngines, type EngineModels } from "./team-models";

const list = (...ids: string[]): ModelOption[] =>
  ids.map((id) => ({ id: id.replace(/^~/, ""), name: id, description: "", main: !id.startsWith("~"), note: "" }));
const models: EngineModels = {
  claude: list("claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5", "~claude-opus-5-5"),
  codex: list("gpt-6.3-astra", "gpt-6.2-astra", "gpt-6.2-sol", "gpt-6-luna"),
  antigravity: list("gemini-4-neon-high", "~gemini-4-carbon-low", "gemini-4-carbon-high", "gemini-4-hydrogen-medium"),
};
const all: AgentEngine[] = ["claude", "codex", "antigravity", "grok"];

describe("a new team's engines and models", () => {
  it("takes each weight's newest model from what the CLI lists", () => {
    expect(modelFor("claude", "deep", models.claude)).toBe("claude-opus-5-6");
    expect(modelFor("codex", "balanced", models.codex)).toBe("gpt-6.2-sol");
    expect(modelFor("codex", "fast", models.codex)).toBe("gpt-6-luna");
    expect(modelFor("antigravity", "deep", models.antigravity)).toBe("gemini-4-carbon-high");
  });

  it("leaves the engine's default when nothing is known to fit", () => {
    expect(modelFor("codex", "deep", list("something-new"))).toBe("");
    expect(modelFor("grok", "deep", list("grok-4.6"))).toBe("");
    expect(modelFor("claude", "deep")).toBe("");
  });

  it("starts from the user's engine and skips the ones not ready", () => {
    expect(teamEngines("codex", all, models)).toEqual(["codex", "claude", "antigravity"]);
    expect(teamEngines("claude", all, { ...models, codex: [], antigravity: undefined })).toEqual(["claude"]);
    expect(teamEngines("claude", ["claude", "codex"], models)).toEqual(["claude", "codex"]);
    expect(teamEngines("grok", all, models)[0]).toBe("grok");
  });

  it("gives rivals and reviewers another engine, with two installed or three", () => {
    const engineOf = (id: string, member: string, engines: AgentEngine[]) =>
      suggestFor(PROJECT_TEMPLATES.find((item) => item.id === id)!.members.find((item) => item.key === member)!.seat, engines, models)!.engine;
    for (const engines of [["claude", "codex"], ["claude", "codex", "antigravity"]] as AgentEngine[][]) {
      expect(engineOf("tournament", "minimal", engines)).not.toBe(engineOf("tournament", "scalable", engines));
      expect(engineOf("debate", "challenge", engines)).not.toBe(engineOf("debate", "proposal", engines));
      expect(engineOf("council", "critic", engines)).not.toBe(engineOf("council", "architect", engines));
      expect(engineOf("research", "checker", engines)).not.toBe(engineOf("research", "writer", engines));
    }
    expect(engineOf("tournament", "scalable", ["claude"])).toBe("claude");
    expect(suggestFor({ weight: "deep", engine: 0 }, [], models)).toBeNull();
  });

  it("reads the seats of a team without a template off its wiring", () => {
    const [lead, dev, reviewer, watcher] = ["lead", "dev", "reviewer", "watcher"].map((id) => newAgentSpec(id));
    lead.collaboration.contacts = ["dev", "reviewer"];
    dev.autonomy = "run";
    reviewer.triggers.after = { agentId: "dev", on: "success" };
    watcher.triggers.schedule = { kind: "daily", at: "09:00", weekdays: [] };
    const seats = inferSeats([lead, dev, reviewer, watcher], "lead");
    expect(seats.get("lead")).toEqual({ weight: "deep", engine: 0 });
    expect(seats.get("dev")).toEqual({ weight: "balanced", engine: 0 });
    expect(seats.get("reviewer")).toEqual({ weight: "deep", engine: 1 });
    expect(seats.get("watcher")).toEqual({ weight: "fast", engine: 0 });
  });
});
