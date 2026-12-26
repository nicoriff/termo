import type { AgentAutonomy, AgentEngine, AgentSpec } from "$lib/core/agents-client";
import type { MessageKey } from "$lib/i18n/translate";

type Suggestion = { icon: string; label: MessageKey; task: MessageKey };

export function taskSuggestions(folder: string, repo: string | null): Suggestion[] {
  const normalize = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/, "");
  const root = repo && normalize(repo);
  if (root && (normalize(folder) === root || normalize(folder).startsWith(root + "/"))) {
    return [
      { icon: "🔍", label: "agents.wizard.idea.review", task: "agents.templates.reviewer.task" },
      { icon: "🐛", label: "agents.templates.bugs.name", task: "agents.templates.bugs.task" },
      { icon: "📊", label: "agents.wizard.idea.summary", task: "agents.templates.dailySummary.task" },
    ];
  }
  return [
    { icon: "📁", label: "agents.wizard.idea.explore", task: "agents.wizard.idea.exploreTask" },
    { icon: "🐛", label: "agents.templates.bugs.name", task: "agents.templates.bugs.task" },
    { icon: "📝", label: "agents.wizard.idea.docs", task: "agents.wizard.idea.docsTask" },
  ];
}

const LAST_ENGINE = "termo.lastAgentEngine";

export function lastAgentEngine(): string | null {
  try {
    return localStorage.getItem(LAST_ENGINE);
  } catch {
    return null;
  }
}

export function rememberAgentEngine(engine: AgentEngine): void {
  try {
    localStorage.setItem(LAST_ENGINE, engine);
  } catch {
    // Storage is optional.
  }
}

export function defaultEngine(installed: AgentEngine[], preferred: string | null) {
  return installed.find((engine) => engine === preferred) ?? installed[0];
}

export function needsAccess(current: AgentAutonomy, proposed: AgentAutonomy): boolean {
  const rank = { read: 0, edit: 1, run: 2 };
  return rank[proposed] > rank[current];
}

export function identityFor(task: string) {
  const first = task.trim().split(/[\n.!?]/)[0] || task.trim();
  const name = Array.from(first.replace(/\s+/g, " ").trim()).slice(0, 54).join("");
  const icon = [
    [/test|prueba/i, "🧪"],
    [/error|bug|fall[ao]/i, "🐛"],
    [/resum|report|informe|summar/i, "📊"],
    [/document|readme/i, "📝"],
    [/revis|review|analiz/i, "🔍"],
    [/monitor|watch/i, "👀"],
  ] as const;
  return { name, icon: icon.find(([pattern]) => pattern.test(task))?.[1] ?? "🤖" };
}

/** Changes the working folder. A folder or repository it watches moves along
 * when it was the same one; one picked apart stays. */
export function moveWorkDir(spec: AgentSpec, to: string): void {
  const from = spec.workDir;
  spec.workDir = to;
  if (spec.triggers.watch?.path === from) spec.triggers.watch.path = to;
  if (spec.triggers.git?.repoPath === from) spec.triggers.git.repoPath = to;
}

/** Count customized categories, independently of how many servers or contacts they contain. */
export function settingsSummary(spec: AgentSpec) {
  const { tools, collaboration: team } = spec;
  const toolsCount = tools.mcp.length + Number(tools.web);
  const collaborationCount = [team.askUser, team.fromConsoles, team.board].filter(Boolean).length + team.contacts.length;
  const customized = [
    toolsCount > 0,
    collaborationCount > 0,
    (spec.gitRole ?? "none") !== "none",
    spec.limits.timeoutMin !== 15,
  ].filter(Boolean).length;
  return { toolsCount, collaborationCount, customized };
}
