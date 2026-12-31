import { listedTools, type ToolId } from "$lib/ai-mode/pattern-table";
import { TOOL_DISPLAY_NAMES } from "$lib/ai-mode/tool-names";
import { t, type MessageKey } from "$lib/i18n/i18n.svelte";

/** The pages of Preferences: what its sidebar lists, and where the command
 * palette and the rest of the app can go straight to. */
export type SectionId =
  | "general"
  | "appearance"
  | "theme"
  | "font"
  | "status-bar"
  | "console"
  | "remote"
  | "shortcuts"
  | "git"
  | "prompt"
  | "ai-mode"
  | "ai-notifications"
  | "ai-agents"
  | "ai-companion"
  | "local-models"
  | "marketplace"
  | `ai-tool-${ToolId}`
  | "mac"
  | "windows"
  | "linux";

/** Sidebar groups that only hold subsections and have no page of their own. */
export type GroupId = "integrations";

/** A product name shows as it is (see CLAUDE.md), the rest translated. */
export type SectionChild = { id: SectionId; tool?: ToolId } & ({ label: MessageKey } | { name: string });

export interface SectionNode {
  id: SectionId | GroupId;
  label: MessageKey;
  children?: SectionChild[];
}

export function sectionName(section: SectionChild | SectionNode): string {
  return "name" in section ? section.name : t(section.label);
}

export function preferenceTree(agentClis: Record<ToolId, boolean> | null): SectionNode[] {
  return [
    { id: "general", label: "preferences.sidebar.general" },
    {
      id: "appearance",
      label: "preferences.sidebar.appearance",
      children: [
        { id: "theme", label: "preferences.sidebar.theme" },
        { id: "font", label: "preferences.sidebar.font" },
        { id: "status-bar", label: "preferences.sidebar.statusBar" },
      ],
    },
    {
      id: "console",
      label: "preferences.sidebar.console",
      children: [
        { id: "remote", label: "preferences.sidebar.remote" },
        { id: "mac", label: "preferences.sidebar.mac" },
        { id: "windows", label: "preferences.sidebar.windows" },
        { id: "linux", label: "preferences.sidebar.linux" },
      ],
    },
    {
      id: "ai-mode",
      label: "preferences.sidebar.aiMode",
      children: [
        { id: "ai-notifications", label: "preferences.sidebar.aiNotifications" },
        { id: "ai-agents", label: "preferences.sidebar.aiAgents" },
        { id: "ai-companion", label: "preferences.sidebar.aiCompanion" },
        { id: "local-models", label: "preferences.sidebar.localModels" },
        // Each agent CLI's own settings: its tab, hooks, status bar and sounds.
        ...listedTools(agentClis).map((tool) => ({ id: `ai-tool-${tool}` as const, name: TOOL_DISPLAY_NAMES[tool], tool })),
      ],
    },
    {
      id: "integrations",
      label: "preferences.sidebar.integrations",
      children: [
        { id: "prompt", label: "preferences.sidebar.prompt" },
        { id: "marketplace", label: "preferences.sidebar.marketplace" },
      ],
    },
    { id: "git", label: "preferences.sidebar.git" },
    { id: "shortcuts", label: "preferences.sidebar.shortcuts" },
  ];
}

/** Every page, with the names of the way to it: "Appearance › Themes". */
export function preferencePages(tree: SectionNode[]): { id: SectionId; path: string }[] {
  return tree.flatMap((node) => [
    ...(node.id === "integrations" ? [] : [{ id: node.id, path: sectionName(node) }]),
    ...(node.children ?? []).map((child) => ({ id: child.id, path: `${sectionName(node)} › ${sectionName(child)}` })),
  ]);
}

/** The page with that id, and the section it's under. */
export function findSection(tree: SectionNode[], id: string): { id: SectionId; parent?: SectionNode["id"] } | null {
  for (const node of tree) {
    if (node.id === id && node.id !== "integrations") return { id: node.id };
    const child = node.children?.find((candidate) => candidate.id === id);
    if (child) return { id: child.id, parent: node.id };
  }
  return null;
}
