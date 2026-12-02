<script lang="ts">
  /**
   * Where something big goes: the computer's disks with the room left on
   * each, so a choice never fills one by surprise, plus any other folder.
   */
  import { open } from "@tauri-apps/plugin-dialog";
  import type { Disk } from "$lib/core/local-models-client";
  import { i18n, t } from "$lib/i18n/i18n.svelte";
  import { diskOf, folderOn, formatBytes, spaceAfter } from "./fit";

  interface Props {
    disks: Disk[];
    /** The chosen folder. */
    value: string;
    /** What will be written there, in bytes (0 when unknown). */
    need?: number;
    /** The folder made on a disk: "Ollama" plus these parts. */
    parts?: string[];
    label: string;
    disabled?: boolean;
    onchange: (path: string) => void;
  }

  let { disks, value, need = 0, parts = [], label, disabled = false, onchange }: Props = $props();

  const chosenDisk = $derived(diskOf(value, disks));

  async function pickFolder(): Promise<void> {
    const picked = await open({ directory: true, title: label, defaultPath: value || undefined });
    if (typeof picked === "string" && picked) onchange(picked);
  }

  function diskLabel(disk: Disk): string {
    return disk.name ? `${disk.mount} · ${disk.name}` : disk.mount;
  }
</script>

<fieldset class="picker" {disabled}>
  <legend>{label}</legend>
  {#each disks as disk (disk.mount)}
    {@const space = need > 0 ? spaceAfter(need, disk.available) : "ok"}
    <label class="disk" class:chosen={chosenDisk?.mount === disk.mount}>
      <input
        type="radio"
        name={label}
        checked={chosenDisk?.mount === disk.mount}
        disabled={space === "full"}
        onclick={() => onchange(folderOn(disk, ...parts))}
      />
      <span class="name">{diskLabel(disk)}</span>
      <span class="free">
        {t("localModels.location.free", {
          free: formatBytes(disk.available, i18n.locale),
          total: formatBytes(disk.total, i18n.locale),
        })}
      </span>
      {#if space === "full"}
        <span class="tag bad">{t("localModels.location.full")}</span>
      {:else if space === "tight"}
        <span class="tag warn">{t("localModels.location.tight")}</span>
      {/if}
      {#if disk.removable}
        <span class="tag">{t("localModels.location.removable")}</span>
      {/if}
    </label>
    <div class="bar" aria-hidden="true">
      <div class="used" style:width="{Math.min(100, ((disk.total - disk.available) / Math.max(1, disk.total)) * 100)}%"></div>
      {#if need > 0 && space !== "full"}
        <div
          class="adds"
          style:left="{((disk.total - disk.available) / Math.max(1, disk.total)) * 100}%"
          style:width="{Math.min(100, (need / Math.max(1, disk.total)) * 100)}%"
        ></div>
      {/if}
    </div>
  {/each}
  <div class="folder-row">
    <code class="folder" title={value}>{value || "—"}</code>
    <button type="button" class="action-btn" onclick={pickFolder}>{t("localModels.location.otherFolder")}</button>
  </div>
</fieldset>

<style>
  .picker {
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 6px;
    padding: 8px 10px 10px;
    margin: 0 0 10px;
    min-width: 0;
  }

  .picker:disabled {
    opacity: 0.6;
  }

  legend {
    font-size: 11px;
    font-weight: 600;
    opacity: 0.8;
    padding: 0 4px;
  }

  .disk {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    margin-top: 6px;
    cursor: pointer;
  }

  .disk .name {
    flex: 1;
    min-width: 0;
  }

  .free {
    font-size: 11px;
    opacity: 0.65;
    white-space: nowrap;
  }

  .bar {
    position: relative;
    height: 3px;
    margin: 3px 0 0 22px;
    border-radius: 2px;
    background: rgba(127, 127, 127, 0.18);
    overflow: hidden;
  }

  .bar .used {
    height: 100%;
    background: rgba(127, 127, 127, 0.55);
  }

  .bar .adds {
    position: absolute;
    top: 0;
    height: 100%;
    background: var(--pane-active-border, #3a6df0);
  }

  .tag {
    flex-shrink: 0;
    padding: 1px 6px;
    border-radius: 4px;
    background: rgba(127, 127, 127, 0.18);
    font-size: 10px;
  }

  .tag.warn {
    color: var(--warning-fg, #d7ba7d);
  }

  .tag.bad {
    color: var(--error-fg, #f48771);
  }

  .folder-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
  }

  .folder {
    flex: 1;
    min-width: 0;
    font-size: 11px;
    opacity: 0.8;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .action-btn {
    font-size: 12px;
    padding: 4px 10px;
    border-radius: 4px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    background: transparent;
    color: inherit;
    cursor: pointer;
    flex-shrink: 0;
  }

  .action-btn:hover:not(:disabled) {
    border-color: var(--pane-active-border, #3a6df0);
  }
</style>
