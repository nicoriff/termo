import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Local models through Ollama (see src-tauri/src/local_models). */

export interface LocalStatus {
  /** Ollama's program, when this computer has it. */
  program: string | null;
  running: boolean;
  version: string | null;
  host: string;
  /** The host is this computer (install, start and move only apply then). */
  local: boolean;
  modelsDir: string | null;
  /** Bytes the models take in that folder. */
  modelsBytes: number;
}

export interface Gpu {
  name: string;
  /** Bytes; 0 when unknown. */
  vram: number;
}

export interface Hardware {
  ramTotal: number;
  ramAvailable: number;
  gpus: Gpu[];
  /** The GPU shares the computer's memory (Apple silicon). */
  unifiedMemory: boolean;
}

export interface Disk {
  mount: string;
  name: string;
  total: number;
  available: number;
  removable: boolean;
}

export interface CatalogEntry {
  tag: string;
  sizeGb: number;
  minMemoryGb: number;
  tier: "small" | "medium" | "large";
  description: { es: string; en: string };
}

export interface LocalModel {
  name: string;
  size: number;
  parameterSize: string;
  quantization: string;
  family: string;
  maxContext: number | null;
  /** It can use tools: what an agent needs. */
  tools: boolean;
  /** Termo's variant with a bigger context: the model it came from. */
  variantOf: string | null;
  context: number | null;
}

export interface LoadedModel {
  name: string;
  size: number;
  sizeVram: number;
}

export interface LocalModels {
  models: LocalModel[];
  loaded: LoadedModel[];
}

export type PullStage = "starting" | "downloading" | "verifying" | "finishing" | "done";

export interface PullProgress {
  model: string;
  stage: PullStage;
  completed: number;
  total: number;
}

export type InstallStage = "downloading" | "installing" | "starting" | "done";

export interface InstallProgress {
  stage: InstallStage;
  completed: number;
  total: number;
}

export type MoveStage = "stopping" | "copying" | "verifying" | "starting" | "cleaning" | "done";

export interface MoveProgress {
  stage: MoveStage;
  completed: number;
  total: number;
}

export const localStatus = (): Promise<LocalStatus> => invoke("local_status");
export const localHardware = (): Promise<Hardware> => invoke("local_hardware");
export const localDisks = (): Promise<Disk[]> => invoke("local_disks");
export const localCatalog = (): Promise<CatalogEntry[]> => invoke("local_catalog");
export const localModels = (): Promise<LocalModels> => invoke("local_models");
/** What a Linux user runs to install Ollama. */
export const localInstallCommand = (): Promise<string> => invoke("local_install_command");
/** Resolves with Ollama's program once installed and running. */
export const installOllama = (dir: string): Promise<string> => invoke("local_install", { dir });
export const cancelOllamaInstall = (): Promise<void> => invoke("local_cancel_install");
export const startOllama = (): Promise<void> => invoke("local_start");
/** Stops this computer's Ollama; it starts again at login or with `startOllama`. */
export const stopOllama = (): Promise<void> => invoke("local_stop");
export const pullModel = (model: string): Promise<void> => invoke("local_pull", { model });
export const cancelPull = (model: string): Promise<void> => invoke("local_cancel_pull", { model });
export const deleteModel = (model: string): Promise<void> => invoke("local_delete", { model });
/** Makes the variant with `context` tokens; resolves with its name. */
export const setModelContext = (model: string, context: number): Promise<string> =>
  invoke("local_set_context", { model, context });
/** Resolves with the new folder once Ollama runs from it. */
export const setModelsDir = (dir: string, moveExisting: boolean): Promise<string> =>
  invoke("local_set_models_dir", { dir, moveExisting });
export const cancelModelsMove = (): Promise<void> => invoke("local_cancel_move");
export const defaultModelsDir = (): Promise<string> => invoke("local_default_models_dir");

export const onPullProgress = (handler: (progress: PullProgress) => void): Promise<UnlistenFn> =>
  listen<PullProgress>("local-model-pull", (event) => handler(event.payload));
export const onInstallProgress = (handler: (progress: InstallProgress) => void): Promise<UnlistenFn> =>
  listen<InstallProgress>("local-install", (event) => handler(event.payload));
export const onMoveProgress = (handler: (progress: MoveProgress) => void): Promise<UnlistenFn> =>
  listen<MoveProgress>("local-model-move", (event) => handler(event.payload));

/** How OpenCode names a local model. */
export const OPENCODE_PREFIX = "ollama/";
