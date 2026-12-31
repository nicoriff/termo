import { describe, expect, it } from "vitest";
import { listedTools, TOOL_IDS, type ToolId } from "./pattern-table";

const having = (...tools: ToolId[]) =>
  Object.fromEntries(TOOL_IDS.map((tool) => [tool, tools.includes(tool)])) as Record<ToolId, boolean>;

describe("the agents that are listed", () => {
  it("leaves Gemini CLI out unless it's installed", () => {
    expect(listedTools(having("claude"))).not.toContain("gemini");
    expect(listedTools(null)).not.toContain("gemini");
    expect(listedTools(having("gemini"))).toContain("gemini");
  });

  it("offers every other agent, installed or not", () => {
    expect(listedTools(having())).toEqual(TOOL_IDS.filter((tool) => tool !== "gemini"));
  });
});
