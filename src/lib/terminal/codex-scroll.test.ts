import { describe, expect, it } from "vitest";
import { PAGE_DOWN, PAGE_UP, showsCodexComposer, WheelPager } from "./codex-scroll";

const px = (deltaY: number) => ({ deltaY, deltaMode: 0 });

describe("WheelPager", () => {
  it("turns each notch of a mouse into a page", () => {
    const pager = new WheelPager();
    expect(pager.key(px(-100), 0)).toBe(PAGE_UP);
    expect(pager.key(px(-100), 50)).toBe(PAGE_UP);
    expect(pager.key(px(100), 100)).toBe(PAGE_DOWN);
    expect(pager.key({ deltaY: -3, deltaMode: 1 }, 150)).toBe(PAGE_UP);
  });

  it("adds a touchpad's small steps up", () => {
    const pager = new WheelPager();
    const keys = Array.from({ length: 20 }, (_, i) => pager.key(px(-10), i * 16)).filter(Boolean);
    expect(keys).toEqual([PAGE_UP, PAGE_UP]);
  });

  it("forgets what was left over after a pause or a change of direction", () => {
    const pager = new WheelPager();
    expect(pager.key(px(-90), 0)).toBeNull();
    expect(pager.key(px(-90), 1000)).toBeNull();
    expect(pager.key(px(90), 1010)).toBeNull();
  });

  it("sends one page at most per event, and none sideways", () => {
    const pager = new WheelPager();
    expect(pager.key(px(-1000), 0)).toBe(PAGE_UP);
    expect(pager.key(px(-10), 10)).toBeNull();
    expect(pager.key(px(0), 20)).toBeNull();
  });
});

describe("showsCodexComposer", () => {
  // As Codex 0.179 draws it.
  const rule = "─".repeat(100);
  const composer = [rule, "› Ask Codex to do anything", rule, "  GPT-6.3-Astra medium · E:\\proj"];
  const latest = [...composer, "  ← for agents · ? for shortcuts"];

  it("recognizes Codex, scrolled back or not, and with several lines typed", () => {
    expect(showsCodexComposer(["• You ran echo hi", "", ...latest, "", ""])).toBe(true);
    expect(showsCodexComposer(["   ↓ Back to bottom · esc", ...composer, "  enter/esc latest · ? shortcuts"])).toBe(true);
    expect(showsCodexComposer([rule, "› first", "  second", rule, "  GPT-6.3-Astra medium"])).toBe(true);
  });

  it("isn't fooled by what Codex leaves behind in a shell", () => {
    expect(showsCodexComposer([...latest, "PS E:\\proj>"])).toBe(false);
    expect(showsCodexComposer(["PS E:\\proj> codex --version", "codex-cli 0.179.0", "PS E:\\proj>"])).toBe(false);
    expect(showsCodexComposer([rule, "some table", rule, "  total"])).toBe(false);
    expect(showsCodexComposer([])).toBe(false);
  });
});
