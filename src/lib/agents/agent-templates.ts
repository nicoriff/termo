import type { AgentAutonomy, AgentGitRole, AgentSchedule, AgentSpec } from "$lib/core/agents-client";
import type { MessageKey } from "$lib/i18n/translate";

/** A ready-made starting point for a local agent. Its texts are
 * catalog keys, so a template reads in the user's language. */
export interface AgentTemplate {
  id: string;
  icon: string;
  name: MessageKey;
  description: MessageKey;
  task: MessageKey;
  instructions: MessageKey;
  autonomy: AgentAutonomy;
  web: boolean;
  schedule: AgentSchedule | null;
  /** Works on a project: the current console's folder is a good default. */
  inProject: boolean;
  watch?: boolean;
  /** Made for the Git panel's code reviews. */
  gitRole?: AgentGitRole;
}

const key = (id: string, field: string) => `agents.templates.${id}.${field}` as MessageKey;

function template(
  id: string,
  icon: string,
  options: Pick<AgentTemplate, "autonomy" | "web" | "schedule" | "inProject" | "gitRole" | "watch">,
): AgentTemplate {
  return {
    id,
    icon,
    name: key(id, "name"),
    description: key(id, "description"),
    task: key(id, "task"),
    instructions: key(id, "instructions"),
    ...options,
  };
}

export const AGENT_TEMPLATES: AgentTemplate[] = [
  template("bugs", "🐛", { autonomy: "read", web: false, schedule: null, inProject: true }),
  template("tests", "🧪", { autonomy: "run", web: false, schedule: null, inProject: true }),
  template("watch", "📁", { watch: true, autonomy: "read", web: false, schedule: null, inProject: true }),
  template("reviewer", "🔍", { autonomy: "read", web: false, schedule: null, inProject: true, gitRole: "reviewer" }),
  template("fixer", "🛠", { autonomy: "edit", web: false, schedule: null, inProject: true, gitRole: "fixer" }),
  template("dailySummary", "📊", {
    autonomy: "read",
    web: false,
    schedule: { kind: "daily", at: "09:00", weekdays: [1, 2, 3, 4, 5] },
    inProject: true,
  }),
  template("tidyFolder", "🧹", { autonomy: "run", web: false, schedule: { kind: "interval", minutes: 60 }, inProject: false }),
  template("docsKeeper", "📝", { autonomy: "edit", web: false, schedule: null, inProject: true }),
  template("researcher", "📚", { autonomy: "read", web: true, schedule: null, inProject: false }),
];

/** Start from the untouched draft on each selection. Access is offered in
 * the editor and must never be granted by picking a card. `here` is the
 * console's folder, offered by default: a template that isn't about a
 * project (tidying up, say) doesn't start on it. */
export function templateDraft(
  original: AgentSpec,
  chosen: AgentTemplate,
  translate: (key: MessageKey) => string,
  here: string | null = null,
): AgentSpec {
  const spec = structuredClone(original);
  if (!chosen.inProject && here && spec.workDir === here) spec.workDir = "";
  spec.icon = chosen.icon;
  spec.name = translate(chosen.name);
  spec.description = translate(chosen.description);
  spec.task = translate(chosen.task);
  spec.instructions = translate(chosen.instructions);
  spec.gitRole = chosen.gitRole ?? "none";
  spec.triggers = {
    schedule: chosen.schedule ? structuredClone(chosen.schedule) : null,
    watch: chosen.watch ? { path: spec.workDir } : null,
    git: null,
    webhook: null,
    after: null,
  };
  return spec;
}
