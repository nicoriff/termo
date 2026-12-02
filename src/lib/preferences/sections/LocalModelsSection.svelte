<script lang="ts">
  /**
   * Preferences → Local models: Ollama installed where the user wants it,
   * the models this computer can run, downloading them, and where they're
   * kept. OpenCode is the agent that uses them (see the OpenCode section).
   */
  import { onMount } from "svelte";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { appConfigStore } from "$lib/core/app-config.svelte";
  import {
    OPENCODE_PREFIX,
    cancelModelsMove,
    cancelOllamaInstall,
    cancelPull,
    deleteModel,
    installOllama,
    localCatalog,
    localDisks,
    localHardware,
    localInstallCommand,
    localModels,
    localStatus,
    onInstallProgress,
    onMoveProgress,
    onPullProgress,
    pullModel,
    setModelContext,
    setModelsDir,
    startOllama,
    stopOllama,
    type CatalogEntry,
    type Disk,
    type Hardware,
    type InstallProgress,
    type LocalModels,
    type LocalStatus,
    type MoveProgress,
    type PullProgress,
  } from "$lib/core/local-models-client";
  import { isLinux } from "$lib/core/platform";
  import { marketplaceStatus } from "$lib/core/marketplace-client";
  import { newTabOptions } from "$lib/layout/new-tab-options.svelte";
  import AgentInstallDialog from "$lib/agent-install/AgentInstallDialog.svelte";
  import { i18n, t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import InstallLocationPicker from "$lib/local-models/InstallLocationPicker.svelte";
  import {
    AGENT_CONTEXT,
    FIT_HINT,
    FIT_LABEL,
    diskOf,
    fitOf,
    folderOn,
    formatBytes,
    formatMemory,
    groupModels,
    hardwareSummary,
    isInstalled,
    roomiestDisk,
    spaceAfter,
    suggested,
    type ModelRow,
    type Readiness,
  } from "$lib/local-models/fit";

  const GB = 1_000_000_000;

  let status = $state<LocalStatus | null>(null);
  let hardware = $state<Hardware | null>(null);
  let disks = $state<Disk[]>([]);
  let catalog = $state<CatalogEntry[]>([]);
  let installed = $state<LocalModels>({ models: [], loaded: [] });
  let error = $state("");

  // Installing Ollama.
  let programDir = $state("");
  let modelsDir = $state("");
  let installing = $state(false);
  let installProgress = $state<InstallProgress | null>(null);
  let linuxCommand = $state("");
  let copied = $state(false);
  let starting = $state(false);
  let stopping = $state(false);

  // Downloads under way, by model.
  let pulls = $state<Record<string, PullProgress>>({});
  let otherModel = $state("");

  // Changing where the models are kept.
  let relocating = $state(false);
  let newModelsDir = $state("");
  let moveExisting = $state(true);
  let moving = $state(false);
  let moveProgress = $state<MoveProgress | null>(null);

  // Models being prepared for agents, or about to be deleted.
  let preparing = $state<Record<string, boolean>>({});
  let confirmDelete = $state<string | null>(null);

  let hostDraft = $state(appConfigStore.ollamaHost);

  // OpenCode, the agent that uses the models: null when not installed,
  // undefined until checked.
  let opencodePath = $state<string | null | undefined>(undefined);
  let installingOpencode = $state(false);

  async function findOpencode(): Promise<void> {
    opencodePath = await marketplaceStatus()
      .then((found) => found.opencodeCli)
      .catch(() => undefined);
  }

  function opencodeInstallClosed(installed: boolean): void {
    installingOpencode = false;
    if (!installed) return;
    void findOpencode();
    newTabOptions.refresh();
  }

  const locale = $derived(i18n.locale);
  const bytes = (value: number) => formatBytes(value, locale);
  const suggestion = $derived(hardware ? suggested(catalog, hardware) : null);
  const summary = $derived(hardware ? hardwareSummary(hardware, catalog) : null);
  const modelsDisk = $derived(status?.modelsDir ? diskOf(status.modelsDir, disks) : null);
  const defaultModel = $derived(appConfigStore.localDefaultModel.replace(OPENCODE_PREFIX, ""));
  const rows = $derived(groupModels(installed.models));
  const catalogNeed = $derived(suggestion ? (catalog.find((entry) => entry.tag === suggestion)?.sizeGb ?? 0) * GB : 0);

  async function refresh(): Promise<void> {
    try {
      status = await localStatus();
      if (status.running) installed = await localModels();
    } catch (err) {
      error = String(err);
    }
  }

  async function load(): Promise<void> {
    const [hw, list, entries] = await Promise.all([localHardware(), localDisks(), localCatalog()]);
    hardware = hw;
    disks = list;
    catalog = entries;
    await refresh();
    // Proposed folders: where Ollama already is, else the roomiest disk.
    const roomy = roomiestDisk(disks);
    programDir = appConfigStore.ollamaDir || (roomy ? folderOn(roomy) : "");
    modelsDir = appConfigStore.ollamaModelsDir || (roomy ? folderOn(roomy, "models") : "");
    if (isLinux) linuxCommand = await localInstallCommand();
  }

  onMount(() => {
    void load();
    void findOpencode();
    const stops = [
      onInstallProgress((progress) => (installProgress = progress)),
      onPullProgress((progress) => (pulls = { ...pulls, [progress.model]: progress })),
      onMoveProgress((progress) => (moveProgress = progress)),
    ];
    return () => stops.forEach((stop) => void stop.then((unlisten) => unlisten()));
  });

  async function install(): Promise<void> {
    error = "";
    installing = true;
    installProgress = null;
    try {
      await installOllama(programDir);
      appConfigStore.setOllamaDir(programDir);
      await refresh();
      // The models folder: only when it isn't where Ollama would put them.
      if (modelsDir && status?.modelsDir && modelsDir !== status.modelsDir) {
        await applyModelsDir(modelsDir, false);
      }
    } catch (err) {
      error = String(err);
    } finally {
      installing = false;
      installProgress = null;
      await refresh();
    }
  }

  async function start(): Promise<void> {
    error = "";
    starting = true;
    try {
      await startOllama();
    } catch (err) {
      error = String(err);
    } finally {
      starting = false;
      await refresh();
    }
  }

  async function stop(): Promise<void> {
    error = "";
    stopping = true;
    try {
      await stopOllama();
    } catch (err) {
      error = String(err);
    } finally {
      stopping = false;
      await refresh();
    }
  }

  async function applyModelsDir(dir: string, move: boolean): Promise<void> {
    moving = true;
    moveProgress = null;
    try {
      const applied = await setModelsDir(dir, move);
      appConfigStore.setOllamaModelsDir(applied);
      relocating = false;
    } catch (err) {
      error = String(err);
    } finally {
      moving = false;
      moveProgress = null;
      disks = await localDisks();
      await refresh();
    }
  }

  /** Downloads `tag`, then prepares it for agents and, when there's no
   * default yet, makes it the one "OpenCode · local" opens with. */
  async function download(tag: string): Promise<void> {
    error = "";
    pulls = { ...pulls, [tag]: { model: tag, stage: "starting", completed: 0, total: 0 } };
    try {
      await pullModel(tag);
      await refresh();
      const model = installed.models.find((m) => m.name === tag || m.name === `${tag}:latest`);
      if (model?.tools) await prepare(model.name, !appConfigStore.localDefaultModel);
    } catch (err) {
      error = String(err);
    } finally {
      const { [tag]: _done, ...rest } = pulls;
      pulls = rest;
      await refresh();
    }
  }

  async function prepare(name: string, makeDefault = false): Promise<void> {
    preparing = { ...preparing, [name]: true };
    try {
      const variant = await setModelContext(name, AGENT_CONTEXT);
      if (makeDefault) appConfigStore.setLocalDefaultModel(OPENCODE_PREFIX + variant);
    } catch (err) {
      error = String(err);
    } finally {
      const { [name]: _done, ...rest } = preparing;
      preparing = rest;
      await refresh();
    }
  }

  async function remove(row: ModelRow): Promise<void> {
    confirmDelete = null;
    error = "";
    try {
      for (const name of row.names) await deleteModel(name);
      if (row.names.includes(defaultModel)) appConfigStore.setLocalDefaultModel("");
    } catch (err) {
      error = String(err);
    }
    await refresh();
    disks = await localDisks();
  }

  async function copyCommand(): Promise<void> {
    await writeText(linuxCommand);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  function saveHost(): void {
    appConfigStore.setOllamaHost(hostDraft);
    // The backend picks the new host up when the config is saved.
    setTimeout(() => void refresh(), 300);
  }

  function percent(progress: { completed: number; total: number } | null): number | null {
    if (!progress || progress.total <= 0) return null;
    return Math.min(100, (progress.completed / progress.total) * 100);
  }

  const READINESS: Record<Readiness, MessageKey> = {
    agents: "localModels.models.forAgents",
    needsContext: "localModels.models.needsContext",
    chatOnly: "localModels.models.chatOnly",
  };

  const INSTALL_STAGE: Record<InstallProgress["stage"], MessageKey> = {
    downloading: "localModels.install.downloading",
    installing: "localModels.install.installing",
    starting: "localModels.install.starting",
    done: "localModels.install.starting",
  };

  const PULL_STAGE: Record<PullProgress["stage"], MessageKey> = {
    starting: "localModels.pull.starting",
    downloading: "localModels.pull.downloading",
    verifying: "localModels.pull.verifying",
    finishing: "localModels.pull.finishing",
    done: "localModels.pull.finishing",
  };

  const MOVE_STAGE: Record<MoveProgress["stage"], MessageKey> = {
    stopping: "localModels.move.stopping",
    copying: "localModels.move.copying",
    verifying: "localModels.move.verifying",
    starting: "localModels.move.starting",
    cleaning: "localModels.move.cleaning",
    done: "localModels.move.cleaning",
  };
</script>

<svelte:window onfocus={() => void refresh()} />

{#snippet progressBar(value: number | null)}
  <div class="progress" aria-hidden="true">
    <div class="fill" class:unknown={value === null} style:width={value === null ? "30%" : `${value}%`}></div>
  </div>
{/snippet}

<section>
  <h3>{t("localModels.title")}</h3>
  <p class="setting-hint first">{t("localModels.intro")}</p>

  {#if hardware}
    <div class="card">
      <div class="card-title">{t("localModels.hardware.title")}</div>
      <div class="facts">
        <span>{t("localModels.hardware.memory", { amount: formatMemory(hardware.ramTotal, locale) })}</span>
        {#each hardware.gpus as gpu (gpu.name)}
          <span>
            {gpu.vram > 0 && !hardware.unifiedMemory
              ? `${gpu.name} · ${t("localModels.hardware.vram", { amount: formatMemory(gpu.vram, locale) })}`
              : gpu.name}
          </span>
        {:else}
          <span>{hardware.unifiedMemory ? t("localModels.hardware.unified") : t("localModels.hardware.noGpu")}</span>
        {/each}
      </div>
      {#if summary}
        <p class="setting-hint">{t(summary.key, { model: summary.model ?? "" })}</p>
      {/if}
    </div>
  {/if}
</section>

{#if status && !status.local}
  <section>
    <p class="setting-hint">{t("localModels.remote", { host: status.host })}</p>
  </section>
{/if}

{#if status && status.local && !status.program}
  <section>
    <h3>{t("localModels.install.title")}</h3>
    {#if isLinux}
      <p class="setting-hint first">{t("localModels.install.linux")}</p>
      <div class="row">
        <code class="command">{linuxCommand}</code>
        <button class="action-btn" onclick={copyCommand}>
          {copied ? t("localModels.install.copied") : t("localModels.install.copy")}
        </button>
      </div>
    {:else}
      <p class="setting-hint first">{t("localModels.install.where")}</p>
      <InstallLocationPicker
        {disks}
        value={programDir}
        need={2 * GB}
        label={t("localModels.install.programFolder")}
        disabled={installing}
        onchange={(path) => (programDir = path)}
      />
      <InstallLocationPicker
        {disks}
        value={modelsDir}
        need={catalogNeed}
        parts={["models"]}
        label={t("localModels.install.modelsFolder")}
        disabled={installing}
        onchange={(path) => (modelsDir = path)}
      />
      <p class="setting-hint">{t("localModels.location.oneFolder")}</p>
      {#if installing}
        <div class="working">
          <span>{t(INSTALL_STAGE[installProgress?.stage ?? "downloading"])}</span>
          {#if installProgress?.stage === "downloading" && installProgress.total > 0}
            <span class="muted">{bytes(installProgress.completed)} / {bytes(installProgress.total)}</span>
          {/if}
          <button class="action-btn" onclick={() => void cancelOllamaInstall()}>{t("localModels.cancel")}</button>
        </div>
        {@render progressBar(installProgress?.stage === "downloading" ? percent(installProgress) : null)}
      {:else}
        <button class="action-btn primary" disabled={!programDir || !modelsDir} onclick={install}>
          {t("localModels.install.button")}
        </button>
      {/if}
    {/if}
  </section>
{/if}

{#if status && status.program && !status.running && !moving}
  <section>
    <div class="state">
      <span class="dot"></span>
      <span>{t("localModels.stopped")}</span>
      <button class="action-btn" disabled={starting} onclick={start}>
        {starting ? t("localModels.starting") : t("localModels.start")}
      </button>
    </div>
  </section>
{/if}

{#if status && (status.running || moving)}
  {#if status.running}
    <section>
      <div class="state">
        <span class="dot ok"></span>
        <span>{t("localModels.running", { version: status.version ?? "" })}</span>
        {#if status.local && status.program}
          <button
            class="action-btn"
            disabled={stopping || Object.keys(pulls).length > 0}
            title={t("localModels.stopHint")}
            onclick={stop}
          >
            {stopping ? t("localModels.stopping") : t("localModels.stop")}
          </button>
        {/if}
      </div>
    </section>
  {/if}

  {#if status.local && status.modelsDir}
    <section>
      <h3>{t("localModels.location.title")}</h3>
      <div class="row">
        <div class="where">
          <code title={status.modelsDir}>{status.modelsDir}</code>
          <span class="muted">
            {[
              t("localModels.location.used", { used: bytes(status.modelsBytes) }),
              modelsDisk ? t("localModels.location.freeOnDisk", { free: bytes(modelsDisk.available) }) : "",
            ]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </div>
        {#if !relocating && !moving}
          <button
            class="action-btn"
            onclick={() => {
              relocating = true;
              newModelsDir = status?.modelsDir ?? "";
            }}>{t("localModels.location.change")}</button
          >
        {/if}
      </div>
      <p class="setting-hint">{t("localModels.location.oneFolder")}</p>
      {#if relocating || moving}
        <div class="relocate">
          <InstallLocationPicker
            {disks}
            value={newModelsDir}
            need={moveExisting ? status.modelsBytes : 0}
            parts={["models"]}
            label={t("localModels.location.newFolder")}
            disabled={moving}
            onchange={(path) => (newModelsDir = path)}
          />
          {#if status.modelsBytes > 0}
            <label class="toggle-row">
              <input type="radio" name="move" checked={moveExisting} disabled={moving} onchange={() => (moveExisting = true)} />
              <span>{t("localModels.location.moveThem", { size: bytes(status.modelsBytes) })}</span>
            </label>
            <label class="toggle-row">
              <input type="radio" name="move" checked={!moveExisting} disabled={moving} onchange={() => (moveExisting = false)} />
              <span>{t("localModels.location.startFresh")}</span>
            </label>
          {/if}
          {#if moving}
            <div class="working">
              <span>{t(MOVE_STAGE[moveProgress?.stage ?? "stopping"])}</span>
              {#if moveProgress?.stage === "copying"}
                <span class="muted">{bytes(moveProgress.completed)} / {bytes(moveProgress.total)}</span>
                <button class="action-btn" onclick={() => void cancelModelsMove()}>{t("localModels.cancel")}</button>
              {/if}
            </div>
            {@render progressBar(moveProgress?.stage === "copying" ? percent(moveProgress) : null)}
          {:else}
            <div class="buttons">
              <button
                class="action-btn primary"
                disabled={!newModelsDir || newModelsDir === status.modelsDir}
                onclick={() => void applyModelsDir(newModelsDir, moveExisting && status!.modelsBytes > 0)}
              >
                {t("localModels.location.apply")}
              </button>
              <button class="action-btn" onclick={() => (relocating = false)}>{t("localModels.cancel")}</button>
            </div>
          {/if}
        </div>
      {/if}
    </section>
  {/if}

  <section>
    <h3>{t("localModels.models.title")}</h3>
    {#if installed.models.length === 0}
      <p class="setting-hint first">{t("localModels.models.none")}</p>
    {:else}
      <div class="group">
        {#each rows as row (row.name)}
          {@const isLoaded = installed.loaded.some((loaded) => row.names.includes(loaded.name))}
          {@const isDefault = !!row.agentModel && defaultModel === row.agentModel}
          <div class="item">
            <div class="row tight">
              <span class="model-name">
                {#if isLoaded}<span class="dot ok" title={t("localModels.models.loaded")}></span>{/if}
                {row.name}
                {#if row.context}<span class="tag">{Math.round(row.context / 1024)}k</span>{/if}
                {#if isDefault}<span class="tag strong">{t("localModels.models.default")}</span>{/if}
              </span>
              <span class="tag" class:good={row.readiness === "agents"}>{t(READINESS[row.readiness])}</span>
            </div>
            <div class="row tight">
              <span class="muted">
                {[row.parameterSize, row.quantization, bytes(row.size)].filter(Boolean).join(" · ")}
              </span>
              <span class="buttons">
                {#if row.readiness === "needsContext"}
                  <button class="link" disabled={preparing[row.name]} onclick={() => void prepare(row.name, !defaultModel)}>
                    {preparing[row.name] ? t("localModels.models.preparing") : t("localModels.models.prepare")}
                  </button>
                {/if}
                {#if row.agentModel && !isDefault}
                  <button class="link" onclick={() => appConfigStore.setLocalDefaultModel(OPENCODE_PREFIX + row.agentModel)}>
                    {t("localModels.models.makeDefault")}
                  </button>
                {/if}
                {#if confirmDelete === row.name}
                  <button class="link bad" onclick={() => void remove(row)}>{t("localModels.models.confirmDelete")}</button>
                  <button class="link" onclick={() => (confirmDelete = null)}>{t("localModels.cancel")}</button>
                {:else}
                  <button class="link" onclick={() => (confirmDelete = row.name)}>{t("localModels.models.delete")}</button>
                {/if}
              </span>
            </div>
          </div>
        {/each}
      </div>
      <p class="setting-hint">{t("localModels.models.contextHint")}</p>
    {/if}
  </section>

  <section>
    <h3>{t("localModels.catalog.title")}</h3>
    <div class="cards">
      {#each catalog as entry (entry.tag)}
        {@const fit = hardware ? fitOf(entry, hardware) : "slow"}
        {@const pull = pulls[entry.tag]}
        {@const have = isInstalled(entry.tag, installed.models)}
        {@const space = modelsDisk ? spaceAfter(entry.sizeGb * GB, modelsDisk.available) : "ok"}
        <div class="card model" class:suggested={suggestion === entry.tag}>
          <div class="row tight">
            <span class="model-name">{entry.tag}</span>
            <span class="fit {fit}" title={t(FIT_HINT[fit])}>{t(FIT_LABEL[fit])}</span>
          </div>
          <p class="setting-hint">{entry.description[locale]}</p>
          {#if suggestion === entry.tag && !have}
            <p class="setting-hint strong">{t("localModels.catalog.suggested")}</p>
          {/if}
          {#if pull}
            <div class="working">
              <span>{t(PULL_STAGE[pull.stage])}</span>
              {#if pull.total > 0}<span class="muted">{bytes(pull.completed)} / {bytes(pull.total)}</span>{/if}
              <button class="action-btn" onclick={() => void cancelPull(entry.tag)}>{t("localModels.cancel")}</button>
            </div>
            {@render progressBar(percent(pull))}
          {:else if have}
            <span class="muted">{t("localModels.catalog.installed")}</span>
          {:else}
            <div class="row tight">
              <button
                class="action-btn"
                disabled={fit === "no" || space === "full"}
                onclick={() => void download(entry.tag)}
              >
                {t("localModels.catalog.download", { size: bytes(entry.sizeGb * GB) })}
              </button>
              {#if space === "full"}
                <span class="warn">{t("localModels.catalog.noSpace")}</span>
              {:else if space === "tight"}
                <span class="warn">{t("localModels.catalog.littleSpace")}</span>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>

    <div class="row other">
      <input
        class="text"
        placeholder={t("localModels.catalog.otherPlaceholder")}
        aria-label={t("localModels.catalog.other")}
        bind:value={otherModel}
      />
      {#if pulls[otherModel.trim()]}
        {@const pull = pulls[otherModel.trim()]}
        <span class="muted">{t(PULL_STAGE[pull.stage])}{#if pull.total > 0} · {Math.round(percent(pull) ?? 0)}%{/if}</span>
        <button class="action-btn" onclick={() => void cancelPull(otherModel.trim())}>{t("localModels.cancel")}</button>
      {:else}
        <button class="action-btn" disabled={!otherModel.trim()} onclick={() => void download(otherModel.trim())}>
          {t("localModels.catalog.downloadOther")}
        </button>
      {/if}
    </div>
    <p class="setting-hint">{t("localModels.catalog.otherHint")}</p>
  </section>
{/if}

{#if error}
  <p class="error">{error}</p>
{/if}

<section>
  <h3>{t("localModels.agent.title")}</h3>
  {#if opencodePath === null}
    <div class="row">
      <span>{t("localModels.agent.missing")}</span>
      <button class="action-btn primary" onclick={() => (installingOpencode = true)}>{t("agentInstall.install")}</button>
    </div>
  {:else if opencodePath}
    <div class="state">
      <span class="dot ok"></span>
      <span>
        {defaultModel
          ? t("localModels.agent.ready", { model: defaultModel.replace(/-ctx\d+k$/, "") })
          : t("localModels.agent.noModel")}
      </span>
    </div>
  {/if}
  <p class="setting-hint">{t("localModels.agent.hint")}</p>
  {#if installingOpencode}
    <AgentInstallDialog tool="opencode" onclose={opencodeInstallClosed} />
  {/if}
</section>

<section>
  <h3>{t("localModels.advanced.title")}</h3>
  <div class="row">
    <label for="ollama-host">{t("localModels.advanced.host")}</label>
    <span class="buttons">
      <input id="ollama-host" class="text" placeholder="http://localhost:11434" bind:value={hostDraft} />
      <button class="action-btn" disabled={hostDraft.trim() === appConfigStore.ollamaHost} onclick={saveHost}>
        {t("localModels.advanced.save")}
      </button>
    </span>
  </div>
  <p class="setting-hint">{t("localModels.advanced.hostHint")}</p>
  <div class="row">
    <label for="local-concurrent">{t("localModels.advanced.concurrent")}</label>
    <input
      id="local-concurrent"
      class="text number"
      type="number"
      min="1"
      max="8"
      value={appConfigStore.localMaxConcurrent}
      onchange={(event) => appConfigStore.setLocalMaxConcurrent(Number(event.currentTarget.value) || 1)}
    />
  </div>
  <p class="setting-hint">{t("localModels.advanced.concurrentHint")}</p>
</section>

<style>
  section {
    margin-bottom: 20px;
  }

  h3 {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    opacity: 0.6;
    margin: 0 0 8px;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 12px;
    margin-bottom: 8px;
  }

  .row.tight {
    margin-bottom: 2px;
  }

  .setting-hint {
    margin: 6px 0 0;
    font-size: 10px;
    opacity: 0.6;
    line-height: 1.5;
  }

  .setting-hint.first {
    margin: 0 0 10px;
    font-size: 11px;
  }

  .setting-hint.strong {
    opacity: 0.9;
    color: var(--pane-active-border, #3a6df0);
  }

  .card {
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 6px;
    padding: 8px 10px;
  }

  .card-title {
    font-size: 11px;
    font-weight: 600;
    opacity: 0.8;
    margin-bottom: 4px;
  }

  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: 12px;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 8px;
    margin-bottom: 10px;
  }

  .card.model {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .card.model .setting-hint {
    margin: 0;
    flex: 1;
  }

  .card.suggested {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .model-name {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    min-width: 0;
  }

  .fit {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 4px;
    background: rgba(127, 127, 127, 0.18);
    white-space: nowrap;
  }

  .fit.good {
    color: var(--success-fg, #89d185);
  }

  .fit.slow {
    color: var(--warning-fg, #d7ba7d);
  }

  .fit.no {
    color: var(--error-fg, #f48771);
  }

  .group {
    border: 1px solid var(--tabbar-border, #3a3a3a);
    border-radius: 6px;
  }

  .item {
    padding: 8px 10px;
  }

  .item + .item {
    border-top: 1px solid var(--tabbar-border, #3a3a3a);
  }

  .tag {
    flex-shrink: 0;
    padding: 1px 6px;
    border-radius: 4px;
    background: rgba(127, 127, 127, 0.18);
    font-size: 10px;
    font-weight: normal;
    opacity: 0.85;
  }

  .tag.good {
    color: var(--success-fg, #89d185);
  }

  .tag.strong {
    color: var(--pane-active-border, #3a6df0);
  }

  .muted {
    font-size: 11px;
    opacity: 0.6;
  }

  .warn {
    font-size: 10px;
    color: var(--warning-fg, #d7ba7d);
  }

  .buttons {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .link {
    border: none;
    background: none;
    padding: 0;
    font: inherit;
    font-size: 11px;
    color: var(--pane-active-border, #3a6df0);
    cursor: pointer;
  }

  .link.bad {
    color: var(--error-fg, #f48771);
  }

  .link:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .state {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--warning-fg, #d7ba7d);
    flex-shrink: 0;
    display: inline-block;
  }

  .dot.ok {
    background: var(--success-fg, #89d185);
  }

  .where {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  code {
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .command {
    flex: 1;
    padding: 4px 6px;
    border-radius: 4px;
    background: rgba(127, 127, 127, 0.12);
  }

  .relocate {
    margin-top: 10px;
  }

  .toggle-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    margin-bottom: 6px;
    cursor: pointer;
  }

  .working {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    margin-top: 4px;
  }

  .progress {
    height: 4px;
    margin-top: 6px;
    border-radius: 2px;
    background: rgba(127, 127, 127, 0.2);
    overflow: hidden;
  }

  .progress .fill {
    height: 100%;
    background: var(--pane-active-border, #3a6df0);
    transition: width 0.2s ease;
  }

  .progress .fill.unknown {
    animation: pulse 1.2s ease-in-out infinite;
  }

  @keyframes pulse {
    0% {
      transform: translateX(-100%);
    }
    100% {
      transform: translateX(350%);
    }
  }

  .text {
    font: inherit;
    font-size: 12px;
    padding: 4px 6px;
    border-radius: 4px;
    border: 1px solid var(--tabbar-border, #3a3a3a);
    background: transparent;
    color: inherit;
    min-width: 0;
    flex: 1;
  }

  .text.number {
    flex: 0 0 60px;
  }

  .row.other .text {
    flex: 1;
  }

  .action-btn {
    font-size: 12px;
    padding: 5px 10px;
    border-radius: 4px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    background: transparent;
    color: inherit;
    cursor: pointer;
    flex-shrink: 0;
  }

  .action-btn.primary {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .action-btn:hover:not(:disabled) {
    border-color: var(--pane-active-border, #3a6df0);
  }

  .action-btn:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .error {
    font-size: 11px;
    color: var(--error-fg, #f48771);
    white-space: pre-wrap;
  }
</style>
