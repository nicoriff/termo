/**
 * What this computer can run, and the space each choice needs: the pure
 * part of Preferences → Local models (tested in Node, so no store imports;
 * it returns message keys for the component to translate).
 */
import type { MessageKey } from "$lib/i18n/i18n.svelte";
import type { CatalogEntry, Disk, Hardware, LocalModel } from "$lib/core/local-models-client";

const GB = 1_000_000_000;

/** "good": fits in the graphics card's memory, fast. "slow": only in the
 * computer's memory, runs mostly on the processor. "no": doesn't fit. */
export type Fit = "good" | "slow" | "no";

/** The memory a model can use on the GPU: the biggest card's, or most of
 * the computer's where they share it (Apple silicon keeps some for itself). */
export function gpuBudget(hardware: Hardware): number {
  if (hardware.unifiedMemory) return hardware.ramTotal * 0.7;
  return Math.max(0, ...hardware.gpus.map((gpu) => gpu.vram));
}

/** The memory a model can use on the processor: most of the computer's,
 * leaving room for the system and the apps. */
export function cpuBudget(hardware: Hardware): number {
  return hardware.ramTotal * 0.75;
}

export function fitOf(entry: Pick<CatalogEntry, "minMemoryGb">, hardware: Hardware): Fit {
  const need = entry.minMemoryGb * GB;
  if (gpuBudget(hardware) >= need) return "good";
  if (cpuBudget(hardware) >= need) return "slow";
  return "no";
}

export const FIT_LABEL: Record<Fit, MessageKey> = {
  good: "localModels.fit.good",
  slow: "localModels.fit.slow",
  no: "localModels.fit.no",
};

export const FIT_HINT: Record<Fit, MessageKey> = {
  good: "localModels.fit.goodHint",
  slow: "localModels.fit.slowHint",
  no: "localModels.fit.noHint",
};

/** The one sentence under "Your computer". */
export function hardwareSummary(hardware: Hardware, catalog: CatalogEntry[]): { key: MessageKey; model?: string } {
  const good = catalog.filter((entry) => fitOf(entry, hardware) === "good");
  if (good.length > 0) {
    const biggest = good.reduce((a, b) => (b.minMemoryGb > a.minMemoryGb ? b : a));
    return { key: "localModels.hardware.fast", model: biggest.tag };
  }
  const slow = catalog.filter((entry) => fitOf(entry, hardware) === "slow");
  if (slow.length > 0) return { key: "localModels.hardware.cpuOnly" };
  return { key: "localModels.hardware.tooSmall" };
}

/** The catalog entry to suggest first: the most capable that runs well,
 * else the smallest that runs at all. */
export function suggested(catalog: CatalogEntry[], hardware: Hardware): string | null {
  const good = catalog.filter((entry) => fitOf(entry, hardware) === "good");
  if (good.length > 0) return good.reduce((a, b) => (b.minMemoryGb > a.minMemoryGb ? b : a)).tag;
  const runs = catalog.filter((entry) => fitOf(entry, hardware) !== "no");
  if (runs.length > 0) return runs.reduce((a, b) => (b.minMemoryGb < a.minMemoryGb ? b : a)).tag;
  return null;
}

/** Room left on a disk after writing `size` bytes. "full": it doesn't fit;
 * "tight": under 10 GB would be left. */
export type Space = "ok" | "tight" | "full";

export function spaceAfter(size: number, available: number): Space {
  if (available < size) return "full";
  if (available - size < 10 * GB) return "tight";
  return "ok";
}

/** The disk to propose: the one with the most room, fixed disks first. */
export function roomiestDisk(disks: Disk[]): Disk | null {
  const fixed = disks.filter((disk) => !disk.removable);
  const pool = fixed.length > 0 ? fixed : disks;
  if (pool.length === 0) return null;
  return pool.reduce((a, b) => (b.available > a.available ? b : a));
}

/** The disk `path` is on: the one mounted at its longest prefix. */
export function diskOf(path: string, disks: Disk[]): Disk | null {
  const windows = /^[a-z]:[\\/]/i.test(path);
  const norm = (p: string) => (windows ? p.replace(/\//g, "\\").toLowerCase() : p);
  const target = norm(path);
  let best: Disk | null = null;
  for (const disk of disks) {
    const mount = norm(disk.mount);
    if (target.startsWith(mount) && (!best || mount.length > norm(best.mount).length)) best = disk;
  }
  return best;
}

/** A folder for Ollama's things on a disk: "D:\Ollama", "/Volumes/Datos/Ollama". */
export function folderOn(disk: Disk, ...parts: string[]): string {
  const windows = /^[a-z]:\\?$/i.test(disk.mount) || disk.mount.includes("\\");
  const sep = windows ? "\\" : "/";
  const base = disk.mount.endsWith(sep) ? disk.mount : disk.mount + sep;
  return base + ["Ollama", ...parts].join(sep);
}

/** Bytes for people: "2.5 GB", "812 MB", "1.3 TB", in the UI's language. */
export function formatBytes(bytes: number, locale: string): string {
  const number = (value: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(value);
  if (bytes >= 1000 * GB) return `${number(bytes / (1000 * GB))} TB`;
  if (bytes >= GB) return `${number(bytes / GB)} GB`;
  return `${number(Math.max(0, bytes) / 1_000_000)} MB`;
}

/** Memory as the computer's specs say it: binary units, so 48 GiB of RAM
 * reads "48 GB" (not "51.5 GB") and a 2 GiB card "2 GB". */
export function formatMemory(bytes: number, locale: string): string {
  const gib = bytes / 1024 ** 3;
  const digits = gib >= 10 ? 0 : 1;
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(gib)} GB`;
}

/** What an installed model is good for, as its badge says. */
export type Readiness = "agents" | "needsContext" | "chatOnly";

/** The context an agent needs at least (OpenCode's own instructions take
 * about 11k tokens). */
export const MIN_AGENT_CONTEXT = 16_384;
/** The context Termo prepares models with. */
export const AGENT_CONTEXT = 32_768;

export function readiness(model: LocalModel): Readiness {
  if (!model.tools) return "chatOnly";
  return (model.context ?? 0) >= MIN_AGENT_CONTEXT ? "agents" : "needsContext";
}

/** The variant of `base` prepared for agents, when there is one. */
export function agentVariant(base: string, models: LocalModel[]): LocalModel | null {
  const variants = models.filter((model) => model.variantOf === base && readiness(model) === "agents");
  return variants.reduce<LocalModel | null>((a, b) => (!a || (b.context ?? 0) > (a.context ?? 0) ? b : a), null);
}

/** One row of the installed list: a model as downloaded, with the variant
 * Termo prepared for agents when there is one. */
export interface ModelRow {
  /** The name shown (the downloaded model's). */
  name: string;
  /** What agents run: the variant, or the model itself when it's ready. */
  agentModel: string | null;
  readiness: Readiness;
  context: number | null;
  size: number;
  parameterSize: string;
  quantization: string;
  /** Everything deleting the row deletes: variants first. */
  names: string[];
}

export function groupModels(models: LocalModel[]): ModelRow[] {
  const rows: ModelRow[] = [];
  const names = new Set(models.map((model) => model.name));
  for (const model of models) {
    // A variant goes under its model, unless that one was deleted.
    if (model.variantOf && names.has(model.variantOf)) continue;
    const variants = models.filter((other) => other.variantOf === model.name);
    const variant = agentVariant(model.name, models);
    const ready = variant ? "agents" : readiness(model);
    rows.push({
      name: model.variantOf ?? model.name,
      agentModel: variant?.name ?? (ready === "agents" ? model.name : null),
      readiness: ready,
      context: variant?.context ?? model.context,
      size: model.size,
      parameterSize: model.parameterSize,
      quantization: model.quantization,
      names: [...variants.map((other) => other.name), model.name],
    });
  }
  return rows;
}

/** Whether `tag` is installed (Ollama adds ":latest" to bare names). */
export function isInstalled(tag: string, models: LocalModel[]): boolean {
  const full = tag.includes(":") ? tag : `${tag}:latest`;
  return models.some((model) => model.name === full);
}
