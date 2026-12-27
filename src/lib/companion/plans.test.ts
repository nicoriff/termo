import { geminiWindows } from "./gemini-plan";
import { describe, expect, it } from "vitest";
import { copilotReading, level, resetTime, windowsOf } from "./plans";

describe("plan readings", () => {
  it("normalizes both timestamp units and preserves unknown resets", () => {
    const window = { windowMinutes: 300, percentage: 10 };
    expect(resetTime({ ...window, resetsAt: 1800000000 })).toBe(1800000000000);
    expect(resetTime({ ...window, resetsAt: 1800000000000 })).toBe(1800000000000);
    expect(resetTime({ ...window, resetsAt: null })).toBeNull();
  });

  it("uses the local calendar day for Copilot and retains counts", () => {
    const row = copilotReading({
      kind: "ok", plan: "pro", resetsOn: "2027-01-01",
      quotas: [{ id: "premium_interactions", percentUsed: 10, remaining: 270, entitlement: 300 }],
    }, 1);
    const [quota] = windowsOf(row);
    expect(resetTime(quota)).toBe(new Date(2027, 0, 1).getTime());
    expect(quota).toMatchObject({ percentage: 10, total: 300, remaining: 270, resetsAt: null });
  });

  it("keeps zero spend distinct from missing data", () => {
    expect(windowsOf({ at: 10, spend: 0 })).toMatchObject([{ kind: "spend", percentage: 0 }]);
    expect(windowsOf({ at: 10, spend: null })).toEqual([]);
  });

  it("reads only known Gemini model rows, including midnight rollovers", () => {
    const now = new Date(2026, 11, 26, 23, 30).getTime();
    const lines = [
      "│ Model usage │",
      "│ Pro         ▬▬▬▬▬  10%  Resets: 12:15 AM (45m) │",
      "│ Flash Lite  ▬▬▬▬▬  100% Resets: 1:00 PM (13h 30m) │",
      "│ Private text ▬▬▬▬▬ 88%  Resets: 8:00 AM │",
    ];
    const rows = geminiWindows(lines, now);
    expect(rows).toHaveLength(2);
    expect(rows[0]).toMatchObject({ label: "Pro", percentage: 10, resetsAt: now + 45 * 60000 });
    expect(rows[1]).toMatchObject({ label: "Flash Lite", percentage: 100, resetsAt: now + 810 * 60000 });
    expect(geminiWindows(lines.slice(1), now)).toEqual([]);
  });

  it("uses the exact threshold for each warning", () => {
    expect([69.9, 70, 90, 100, 101].map(level)).toEqual(["normal", "watch", "high", "full", "full"]);
  });
});
