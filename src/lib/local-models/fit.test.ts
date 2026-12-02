import { describe, expect, it } from "vitest";
import {
  agentVariant,
  diskOf,
  fitOf,
  folderOn,
  formatBytes,
  formatMemory,
  groupModels,
  hardwareSummary,
  isInstalled,
  readiness,
  roomiestDisk,
  spaceAfter,
  suggested,
} from "./fit";
import type { CatalogEntry, Disk, Hardware, LocalModel } from "$lib/core/local-models-client";

const GB = 1_000_000_000;
const GIB = 1024 ** 3;

const hw = (ramGb: number, vramGib: number, unified = false): Hardware => ({
  ramTotal: ramGb * GB,
  ramAvailable: ramGb * GB * 0.6,
  gpus: vramGib ? [{ name: "GPU", vram: vramGib * GIB }] : [],
  unifiedMemory: unified,
});

const entry = (tag: string, minMemoryGb: number): CatalogEntry => ({
  tag,
  sizeGb: minMemoryGb * 0.7,
  minMemoryGb,
  tier: "small",
  description: { es: "x", en: "x" },
});

const catalog = [entry("tiny", 4), entry("small", 6), entry("medium", 11), entry("large", 28)];

const model = (name: string, tools: boolean, context: number | null, variantOf: string | null = null): LocalModel => ({
  name,
  size: GB,
  parameterSize: "4B",
  quantization: "Q4",
  family: "qwen3",
  maxContext: 262144,
  tools,
  variantOf,
  context,
});

describe("fitOf", () => {
  it("is good when it fits the graphics card", () => {
    expect(fitOf(entry("x", 11), hw(32, 12))).toBe("good");
  });
  it("is slow when only the computer's memory holds it", () => {
    // This machine: a 2 GB card and 48 GB of memory.
    expect(fitOf(entry("x", 6), hw(48, 2))).toBe("slow");
  });
  it("doesn't fit when neither holds it", () => {
    expect(fitOf(entry("x", 28), hw(16, 0))).toBe("no");
  });
  it("uses most of the shared memory on Apple silicon", () => {
    expect(fitOf(entry("x", 22), hw(36, 0, true))).toBe("good");
  });
});

describe("summary and suggestion", () => {
  it("names the biggest model that runs well", () => {
    expect(hardwareSummary(hw(32, 12), catalog)).toEqual({ key: "localModels.hardware.fast", model: "medium" });
    expect(suggested(catalog, hw(32, 12))).toBe("medium");
  });
  it("says it runs on the processor only, and suggests the smallest", () => {
    expect(hardwareSummary(hw(48, 2), catalog).key).toBe("localModels.hardware.cpuOnly");
    expect(suggested(catalog, hw(48, 2))).toBe("tiny");
  });
  it("says when nothing fits", () => {
    expect(hardwareSummary(hw(4, 0), catalog).key).toBe("localModels.hardware.tooSmall");
    expect(suggested(catalog, hw(4, 0))).toBeNull();
  });
});

describe("space", () => {
  it("warns before a disk fills up", () => {
    expect(spaceAfter(5 * GB, 100 * GB)).toBe("ok");
    expect(spaceAfter(5 * GB, 12 * GB)).toBe("tight");
    expect(spaceAfter(5 * GB, 4 * GB)).toBe("full");
  });

  const disks: Disk[] = [
    { mount: "C:\\", name: "", total: 1000 * GB, available: 900 * GB, removable: false },
    { mount: "D:\\", name: "Aplicaciones", total: 2000 * GB, available: 1300 * GB, removable: false },
    { mount: "F:\\", name: "USB", total: 4000 * GB, available: 3900 * GB, removable: true },
  ];

  it("proposes the fixed disk with the most room", () => {
    expect(roomiestDisk(disks)?.mount).toBe("D:\\");
    expect(roomiestDisk([])).toBeNull();
  });
  it("finds a folder's disk", () => {
    expect(diskOf("d:/Ollama/models", disks)?.mount).toBe("D:\\");
    expect(diskOf("/home/x", disks)).toBeNull();
    const unix: Disk[] = [
      { mount: "/", name: "", total: 1, available: 1, removable: false },
      { mount: "/Volumes/Datos", name: "Datos", total: 1, available: 1, removable: false },
    ];
    expect(diskOf("/Volumes/Datos/Ollama", unix)?.mount).toBe("/Volumes/Datos");
    expect(diskOf("/Users/me", unix)?.mount).toBe("/");
  });
  it("makes an Ollama folder on a disk", () => {
    expect(folderOn(disks[1], "models")).toBe("D:\\Ollama\\models");
    expect(folderOn({ ...disks[1], mount: "/Volumes/Datos" })).toBe("/Volumes/Datos/Ollama");
    expect(folderOn({ ...disks[1], mount: "/" }, "models")).toBe("/Ollama/models");
  });
});

describe("formatBytes", () => {
  it("picks the unit", () => {
    expect(formatBytes(2.5 * GB, "en")).toBe("2.5 GB");
    expect(formatBytes(2.5 * GB, "es")).toBe("2,5 GB");
    expect(formatBytes(812_000_000, "en")).toBe("812 MB");
    expect(formatBytes(1300 * GB, "en")).toBe("1.3 TB");
  });
  it("writes memory in binary units, as specs do", () => {
    expect(formatMemory(51_496_275_968, "en")).toBe("48 GB");
    expect(formatMemory(2 * GIB, "es")).toBe("2 GB");
    expect(formatMemory(1.5 * GIB, "es")).toBe("1,5 GB");
  });
});

describe("models", () => {
  const models = [
    model("qwen3:4b", true, null),
    model("qwen3:4b-ctx32k", true, 32768, "qwen3:4b"),
    model("llava:7b", false, null),
  ];
  it("says what each is good for", () => {
    expect(readiness(models[0])).toBe("needsContext");
    expect(readiness(models[1])).toBe("agents");
    expect(readiness(models[2])).toBe("chatOnly");
  });
  it("finds the variant prepared for agents", () => {
    expect(agentVariant("qwen3:4b", models)?.name).toBe("qwen3:4b-ctx32k");
    expect(agentVariant("llava:7b", models)).toBeNull();
  });
  it("shows a model once, with the variant prepared for agents", () => {
    const rows = groupModels(models);
    expect(rows.map((row) => [row.name, row.readiness, row.agentModel])).toEqual([
      ["qwen3:4b", "agents", "qwen3:4b-ctx32k"],
      ["llava:7b", "chatOnly", null],
    ]);
    expect(rows[0].names).toEqual(["qwen3:4b-ctx32k", "qwen3:4b"]);
    expect(rows[0].context).toBe(32768);
  });
  it("keeps a variant whose model was deleted", () => {
    const rows = groupModels([model("qwen3:4b-ctx32k", true, 32768, "qwen3:4b")]);
    expect(rows.map((row) => [row.name, row.agentModel])).toEqual([["qwen3:4b", "qwen3:4b-ctx32k"]]);
  });
  it("knows what's installed", () => {
    expect(isInstalled("qwen3:4b", models)).toBe(true);
    expect(isInstalled("granite4", [model("granite4:latest", true, null)])).toBe(true);
    expect(isInstalled("gemma4:12b", models)).toBe(false);
  });
});
