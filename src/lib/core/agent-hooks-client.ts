import { invoke } from "@tauri-apps/api/core";
import { installAntigravityStatusLine } from "./status-line-client";

export type AgentTool = "claude" | "codex" | "gemini" | "copilot" | "grok" | "opencode" | "antigravity";

export interface AgentHooksStatus {
  claude: boolean;
  codex: boolean;
  gemini: boolean;
  copilot: boolean;
  grok: boolean;
  opencode: boolean;
  antigravity: boolean;
}

export function getAgentHooksStatus(): Promise<AgentHooksStatus> {
  return invoke("agent_hooks_status");
}

export function installAgentHooks(tool: AgentTool): Promise<void> {
  return invoke("install_agent_hooks", { tool });
}

/** Everything Termo needs to know what the agent is doing, for the places
 * that set it up in one go. No hook of Antigravity CLI's says that a tool
 * waits for approval: its status line does. */
export async function connectAgent(tool: AgentTool): Promise<void> {
  await installAgentHooks(tool);
  if (tool === "antigravity") await installAntigravityStatusLine();
}

export function uninstallAgentHooks(tool: AgentTool): Promise<void> {
  return invoke("uninstall_agent_hooks", { tool });
}
