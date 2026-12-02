<script lang="ts">
  /**
   * Ollama, for whoever uses local models: whether it's running and which
   * model is in memory, with how much of it sits on the graphics card.
   * Clicking opens Preferences → Local models.
   */
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { LoadedModel } from "$lib/core/local-models-client";
  import { openPreferencesWindow } from "$lib/core/window-client";
  import { i18n, t } from "$lib/i18n/i18n.svelte";
  import { formatBytes } from "$lib/local-models/fit";

  /** Often enough to follow a model loading for a run; it's two quick calls. */
  const POLL_MS = 15_000;

  let running = $state<boolean | null>(null);
  let loaded = $state<LoadedModel[]>([]);

  async function poll(): Promise<void> {
    try {
      const brief = await invoke<{ running: boolean; loaded: LoadedModel[] }>("local_brief");
      running = brief.running;
      loaded = brief.loaded;
    } catch {
      running = false;
      loaded = [];
    }
  }

  onMount(() => {
    void poll();
    const timer = setInterval(() => void poll(), POLL_MS);
    return () => clearInterval(timer);
  });

  /** "qwen3:4b-ctx32k" reads as "qwen3:4b". */
  const short = (name: string) => name.replace(/-ctx\d+k$/, "");
  const label = $derived(
    running === false
      ? t("statusBar.ollamaOff")
      : loaded.length > 0
        ? `Ollama · ${loaded.map((model) => short(model.name)).join(", ")}`
        : "Ollama",
  );
  const hint = $derived(
    loaded.length > 0
      ? loaded
          .map((model) =>
            t("statusBar.ollamaLoaded", {
              model: short(model.name),
              vram: formatBytes(model.sizeVram, i18n.locale),
              total: formatBytes(model.size, i18n.locale),
            }),
          )
          .join("\n")
      : running
        ? t("statusBar.ollamaIdle")
        : t("statusBar.ollamaOffHint"),
  );
</script>

{#if running !== null}
  <button class="status-item" title={hint} onclick={() => void openPreferencesWindow("local-models")}>
    <span class="status-dot" style:background={running ? "#89d185" : "#8a8a8a"} aria-hidden="true"></span>{label}
  </button>
{/if}
