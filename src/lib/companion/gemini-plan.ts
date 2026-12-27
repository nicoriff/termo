import type { Reading, WindowUsage } from "./plans";

// Gemini CLI renders these figures in /model but doesn't put them in its
// session files. Keep only known tier labels and numbers from that table.
const key = "termo.companion.gemini.v1";
export const geminiChange = "termo-gemini-usage";

export function geminiWindows(lines: string[], now: number): WindowUsage[] {
  const start = lines.findIndex(line => /^[│\s]*Model usage[│\s]*$/.test(line));
  if (start < 0) return [];
  const windows: WindowUsage[] = [];
  for (const line of lines.slice(start + 1, start + 5)) {
    const match = line.match(/^[│\s]*(Pro|Flash Lite|Flash)\s*▬+\s+(\d{1,3})%\s+Resets:\s*(\d{1,2}):(\d\d)\s*([AP]M)/);
    if (!match) continue;
    const [, label, percent, hour, minute, period] = match;
    if (+percent > 100 || +hour > 12 || +hour < 1 || +minute > 59) continue;
    const reset = new Date(now);
    reset.setHours(+hour % 12 + (period === "PM" ? 12 : 0), +minute, 0, 0);
    const duration = line.match(/\((?:(\d+)h\s*)?(?:(\d+)m)?\)/);
    if (duration) {
      const target = now + (Number(duration[1] ?? 0) * 60 + Number(duration[2] ?? 0)) * 60000;
      reset.setDate(reset.getDate() + Math.round((target - reset.getTime()) / 86400000));
    } else if (reset.getTime() < now) reset.setDate(reset.getDate() + 1);
    windows.push({ label, percentage: +percent, resetsAt: reset.getTime(), windowMinutes: null });
  }
  return windows;
}

export function geminiReading(): Reading | undefined {
  try {
    const row = JSON.parse(localStorage.getItem(key) ?? "null");
    if (Array.isArray(row?.windows) && Number.isFinite(row.at)) return row;
  } catch { /* No cached model quotas. */ }
}

export function captureGemini(lines: string[]) {
  if (!lines.some(line => line.includes("Model usage"))) return;
  const at = Date.now();
  const windows = geminiWindows(lines, at);
  if (!windows.length || JSON.stringify(geminiReading()?.windows) === JSON.stringify(windows)) return;
  try {
    localStorage.setItem(key, JSON.stringify({ at, windows }));
    window.dispatchEvent(new Event(geminiChange));
  } catch { /* Storage unavailable. */ }
}
