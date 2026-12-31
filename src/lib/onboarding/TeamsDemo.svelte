<script lang="ts">
  import { fade, fly } from "svelte/transition";
  import ConsoleIcon from "$lib/agent-launch/ConsoleIcon.svelte";
  import "$lib/agents/team-activity.css";
  import { t, type MessageKey } from "$lib/i18n/i18n.svelte";
  import { themeStore } from "$lib/theme/theme-store.svelte";
  import {
    GRAPH,
    TEAM_ENGINES,
    TEAM_MEMBERS,
    TEAM_MODES,
    YOU,
    teamLayout,
    teamLinks,
    wirePath,
    type ChatLine,
    type MemberState,
    type TeamFrame,
    type TeamKind,
    type TeamMode,
  } from "./team-scenes";

  /** A small team at work: its members, as in the real diagrams, and the
   * composer below. Clicking a member asks it something. */
  let {
    kind,
    mode,
    frame,
    onmode,
    onask,
  }: {
    kind: TeamKind;
    mode: TeamMode;
    frame: TeamFrame;
    onmode: (mode: TeamMode) => void;
    onask: (member: number) => void;
  } = $props();

  /** The ones the real diagrams use (see team-display.ts). */
  const TONES = { working: "blue", waiting: "yellow", success: "green", idle: "brightBlack" } as const;

  const spots = $derived(teamLayout(kind));
  const names = $derived(
    TEAM_MEMBERS[kind].members.map((member) =>
      t(`agents.projects.templates.${TEAM_MEMBERS[kind].template}.agents.${member}.name` as MessageKey),
    ),
  );
  const nameOf = (member: number) => (member === YOU ? t("agents.teams.you") : names[member]);

  function stateText(state: MemberState): string {
    if (state.tone === "waiting") return t("onboarding.team.teams.does.wait");
    if (state.tone === "success") return t("agents.teams.flow.done");
    return state.does ? t(`onboarding.team.teams.does.${state.does}`) : t("agents.teams.available");
  }

  const lineText = (line: ChatLine) =>
    line.says === "plan" ? t("onboarding.team.teams.chat.plan", { n: line.steps }) : t(`onboarding.team.teams.chat.${line.says}`);
</script>

<div class="teams">
  <div class="graph" style:aspect-ratio="{GRAPH.width} / {GRAPH.height}">
    <svg viewBox="0 0 {GRAPH.width} {GRAPH.height}" aria-hidden="true">
      {#key kind}
        <g in:fade={{ duration: 300, delay: 200 }}>
          {#each teamLinks(kind) as [from, to]}
            <path class="link" d={wirePath(kind, from, to)} />
          {/each}
        </g>
      {/key}
      {#each frame.wires as wire (`${kind}${wire.from}>${wire.to}`)}
        <path
          class="team-wire"
          data-tone="working"
          style:--signal={themeStore.current.colors.blue}
          d={wirePath(kind, wire.from, wire.to)}
          in:fade={{ duration: 160 }}
        />
      {/each}
    </svg>
    <!-- By position, so that changing the kind of team moves the same cards. -->
    {#each names as name, member (member)}
      {@const state = frame.members[member]}
      <button
        type="button"
        class="member team-signal"
        data-tone={state.tone}
        style:--signal={themeStore.current.colors[TONES[state.tone]]}
        style:left="{(100 * spots[member].x) / GRAPH.width}%"
        style:top="{(100 * spots[member].y) / GRAPH.height}%"
        title={t("onboarding.team.teams.askMember", { name })}
        onclick={() => onask(member)}
        transition:fade={{ duration: 200 }}
      >
        <span class="name"><ConsoleIcon kind={TEAM_ENGINES[member]} size={13} /><b>{name}</b></span>
        <span class="signal-text">{stateText(state)}</span>
      </button>
    {/each}
  </div>

  <div class="composer">
    <div class="modes" role="group" aria-label={t("onboarding.team.teams.modesLabel")}>
      {#each TEAM_MODES as id (id)}
        <button type="button" aria-pressed={mode === id} onclick={() => onmode(id)}>{t(`agents.teams.${id}`)}</button>
      {/each}
    </div>
    <!-- Not announced: it changes on its own all the time. -->
    <ul class="chat" aria-hidden="true">
      {#each frame.chat.slice(-3) as line (line.says)}
        <li class:you={line.from === YOU} class:plan={line.says === "plan"} in:fly={{ y: 8, duration: 200 }}>
          {#if line.from !== null}<b>{nameOf(line.from)}</b>{/if}
          <span>{lineText(line)}</span>
        </li>
      {/each}
    </ul>
  </div>
</div>

<style>
  .teams {
    width: min(100%, 420px);
    display: flex;
    flex-direction: column;
    font-size: 11px;
  }

  .graph {
    position: relative;
    width: 100%;
  }

  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  path {
    fill: none;
  }

  .link {
    stroke: currentColor;
    stroke-width: 1.5;
    opacity: 0.2;
  }

  .member {
    position: absolute;
    transform: translate(-50%, -50%);
    box-sizing: border-box;
    width: 31.5%;
    min-height: 44px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    padding: 5px 7px;
    border-radius: 8px;
    font: inherit;
    font-size: 11px;
    text-align: left;
    cursor: pointer;
    transition:
      left 420ms ease,
      top 420ms ease;
  }

  .member:hover,
  .member:focus-visible {
    outline: 2px solid var(--pane-active-border, #3a6df0);
    outline-offset: 2px;
  }

  .name {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .name b,
  .signal-text {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .name b {
    font-weight: 600;
  }

  .signal-text {
    font-size: 10px;
  }

  .signal-text::before {
    content: "";
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-right: 5px;
    border-radius: 50%;
    background: var(--signal);
  }

  .composer {
    box-sizing: border-box;
    padding: 8px;
    border: 1px solid var(--tabbar-border, #2a2a2a);
    border-radius: 8px;
    background: var(--tabbar-active-bg-solid, #1e1e1e);
  }

  .modes {
    display: flex;
    gap: 4px;
  }

  .modes button {
    flex: 1 1 auto;
    padding: 4px 6px;
    border: 1px solid transparent;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .modes button:hover {
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }

  .modes button:focus-visible {
    outline: 2px solid var(--pane-active-border, #3a6df0);
  }

  .modes button[aria-pressed="true"] {
    border-color: var(--pane-active-border, #3a6df0);
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
  }

  /* As tall as it gets, so nothing above moves as the lines come in. */
  .chat {
    height: 78px;
    margin: 8px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    list-style: none;
    overflow: hidden;
  }

  .chat li {
    align-self: flex-start;
    box-sizing: border-box;
    max-width: 92%;
    padding: 3px 8px;
    border-radius: 8px;
    background: var(--titlebar-hover-bg, rgba(255, 255, 255, 0.08));
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .chat li.you {
    align-self: flex-end;
    background: var(--tab-focus-bg, rgba(58, 109, 240, 0.35));
  }

  .chat li.plan {
    border: 1px dashed var(--pane-active-border, #3a6df0);
  }

  .chat b {
    margin-right: 4px;
    font-weight: 600;
  }

  /* The picture is only as tall as the diagram there. */
  @media (max-width: 680px) {
    .teams {
      width: min(100%, 330px);
    }

    .composer {
      display: none;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .member {
      transition: none;
    }
  }
</style>
