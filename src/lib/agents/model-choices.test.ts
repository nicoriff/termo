import { describe, expect, it } from "vitest";
import type { ModelOption } from "$lib/core/agents-client";
import { modelChoices } from "./model-choices";

const model = (id: string, main: boolean, note = ""): ModelOption => ({ id, name: id.toUpperCase(), description: "", main, note });
const key = (name: string) => name.split(".").pop()!;

describe("modelChoices", () => {
  it("puts the default first and the lesser ones under a heading", () => {
    const choices = modelChoices([model("old", false), model("new", true, "beta")], "new", key);
    expect(choices.map((choice) => [choice.value, choice.label, choice.group])).toEqual([
      ["", "defaultModel", undefined],
      ["new", "NEW · beta", undefined],
      ["old", "OLD", "modelOthers"],
    ]);
  });

  it("keeps the one set when the CLI no longer lists it, or hasn't answered", () => {
    expect(modelChoices([model("new", true)], "gone", key).map((choice) => choice.value)).toEqual(["", "gone", "new"]);
    expect(modelChoices(undefined, "", key, "Its own")).toEqual([{ value: "", label: "Its own", title: "modelDefault" }]);
  });
});

/** A native one can't be styled like the rest: SettingDropdown or RichSelect. */
it("no component brings back a native combo", () => {
  const files = Object.entries(import.meta.glob<string>("/src/**/*.svelte", { query: "?raw", import: "default", eager: true }));
  const native = files.filter(([, source]) => /<(select|datalist)\b/.test(source.replace(/\/\*[\s\S]*?\*\//g, "")));
  expect(files.length).toBeGreaterThan(50);
  expect(native.map(([file]) => file)).toEqual([]);
});
