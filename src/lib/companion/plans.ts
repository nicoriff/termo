import type { PlanWindow } from "../ai-mode/agent-status-store.svelte";
import type { CopilotPlanUsage } from "../core/copilot-usage-client";

export interface WindowUsage extends PlanWindow {
  label?: string;
  kind?: "chat" | "premium_interactions" | "spend";
  remaining?: number;
  total?: number;
  resetsOn?: string | null;
}

export interface Reading {
  at: number;
  windows?: WindowUsage[];
  spend?: number | null;
  plan?: string | null;
  tier?: string | null;
  balance?: string | null;
  resets?: number | null;
  signedOut?: boolean;
  ignoreBefore?: number;
  tokens?: number;
  providers?: { provider: string; tokens: number }[];
}

export function copilotReading(data: Extract<CopilotPlanUsage, { kind: "ok" }>, at: number): Reading {
  return {
    at, plan: data.plan,
    windows: data.quotas.map(q => ({
      kind: q.id, percentage: q.percentUsed, total: q.entitlement, remaining: q.remaining,
      windowMinutes: null, resetsAt: null, resetsOn: data.resetsOn,
    })),
  };
}

export function windowsOf(reading?: Reading): WindowUsage[] {
  const windows = reading?.windows ?? [];
  return reading?.spend == null ? windows : [...windows, {
    kind: "spend", windowMinutes: null, percentage: reading.spend, resetsAt: null,
  }];
}

export function resetTime(window: WindowUsage): number | null {
  if (window.resetsAt) return window.resetsAt > 1e12 ? window.resetsAt : window.resetsAt * 1000;
  // GitHub reports a calendar date without a time or a timezone.
  if (!window.resetsOn || !/^\d{4}-\d{2}-\d{2}$/.test(window.resetsOn)) return null;
  const [year, month, day] = window.resetsOn.split("-").map(Number);
  return new Date(year, month - 1, day).getTime();
}

export function level(percent: number) {
  return percent >= 100 ? "full" : percent >= 90 ? "high" : percent >= 70 ? "watch" : "normal";
}
