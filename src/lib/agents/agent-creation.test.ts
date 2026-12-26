import { describe, expect, it } from "vitest";
import { defaultEngine, identityFor, moveWorkDir, needsAccess, settingsSummary, taskSuggestions } from "./agent-creation";
import { AGENT_TEMPLATES, templateDraft } from "./agent-templates";
import { newAgentSpec, specProblems } from "./agent-spec";

describe("local agent creation", () => {
  it("needs only a task to build a valid manual, read-only agent", () => {
    const task = "  Resumí los cambios. Agrupá por tema.";
    const spec = { ...newAgentSpec("test"), task, ...identityFor(task) };
    expect(spec.name).toBe("Resumí los cambios");
    expect(spec.icon).toBe("📊");
    expect(specProblems(spec)).toEqual([]);
    expect(spec.autonomy).toBe("read");
    expect(spec.tools.web).toBe(false);
    expect(Object.values(spec.triggers).every((trigger) => trigger === null)).toBe(true);
  });

  it("preserves full Unicode characters in long names", () => {
    expect(identityFor("📝".repeat(80)).name).toBe("📝".repeat(54));
    expect(identityFor("   ").name).toBe("");
  });

  it("prefers an installed engine and handles an empty machine", () => {
    expect(defaultEngine(["claude", "codex"], "codex")).toBe("codex");
    expect(defaultEngine(["gemini"], "codex")).toBe("gemini");
    expect(defaultEngine([], "codex")).toBeUndefined();
  });

  it("offers access only for higher permissions", () => {
    expect(needsAccess("read", "edit")).toBe(true);
    expect(needsAccess("edit", "run")).toBe(true);
    expect(needsAccess("run", "edit")).toBe(false);
    expect(needsAccess("read", "read")).toBe(false);
  });

  it("counts each customized settings category once and follows resets", () => {
    const spec = newAgentSpec("settings");
    expect(settingsSummary(spec)).toEqual({ customized: 0, toolsCount: 0, collaborationCount: 0 });
    spec.tools.web = true;
    spec.tools.mcp.push({ name: "demo", config: {} });
    spec.collaboration.contacts.push("peer");
    spec.collaboration.askUser = true;
    expect(settingsSummary(spec)).toEqual({ customized: 2, toolsCount: 2, collaborationCount: 2 });
    spec.limits.timeoutMin = 30;
    spec.gitRole = "reviewer";
    expect(settingsSummary(spec).customized).toBe(4);
    spec.gitRole = "none";
    spec.limits.timeoutMin = 15;
    expect(settingsSummary(spec).customized).toBe(2);
  });

  it("offers three task-only suggestions appropriate to the folder", () => {
    const repo = taskSuggestions("E:\\code\\src", "E:/code");
    expect(repo).toHaveLength(3);
    expect(repo.map(s => s.task)).toContain("agents.templates.dailySummary.task");
    const folder = taskSuggestions("E:/code2", "E:/code");
    expect(folder).toHaveLength(3);
    expect(folder).toEqual(taskSuggestions("", null));
    expect(folder).not.toEqual(repo);
  });

  it("starts on the console's folder only the templates about a project", () => {
    const draft = { ...newAgentSpec("draft"), workDir: "here" };
    for (const template of AGENT_TEMPLATES) {
      expect(templateDraft(draft, template, key => key, "here").workDir).toBe(template.inProject ? "here" : "");
      expect(templateDraft(draft, template, key => key, "elsewhere").workDir).toBe("here");
    }
  });

  it("moves what it watches along with the working folder, unless picked apart", () => {
    const spec = { ...newAgentSpec("move"), workDir: "a" };
    spec.triggers.watch = { path: "a" };
    spec.triggers.git = { repoPath: "other", event: "commit" };
    moveWorkDir(spec, "b");
    expect(spec.workDir).toBe("b");
    expect(spec.triggers.watch.path).toBe("b");
    expect(spec.triggers.git.repoPath).toBe("other");
  });

  it("keeps the original draft intact and never grants template permissions", () => {
    const draft = newAgentSpec("draft");
    draft.workDir = "project";
    draft.task = "my task";
    draft.triggers.git = { repoPath: "project", event: "push" };
    const original = structuredClone(draft);
    expect(AGENT_TEMPLATES).toHaveLength(9);
    for (const template of AGENT_TEMPLATES) {
      const applied = templateDraft(draft, template, key => key);
      expect(applied.autonomy).toBe("read");
      expect(applied.tools.web).toBe(false);
      expect(applied.triggers.git).toBeNull();
      expect(applied.triggers.schedule).toEqual(template.schedule);
      expect(applied.triggers.watch).toEqual(template.watch ? { path: "project" } : null);
      applied.tools.web = true;
      applied.task = "changed";
      expect(draft).toEqual(original);
    }
  });
});
