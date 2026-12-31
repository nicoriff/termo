import { aiEngine } from "../agents/ai-engine.svelte";
import { agentsStore } from "../agents/agents-store.svelte";
import { orchestrationStore } from "../agents/orchestration-store.svelte";
import { aiStatusStore } from "../ai-mode/ai-status-store.svelte";
import { requestQuit } from "../app/quit";
import { uiRequests } from "../app/ui-requests.svelte";
import { appConfigStore } from "../core/app-config.svelte";
import type { ShortcutAction } from "../core/shortcuts";
import { resolveShellArgs } from "../core/shell-args";
import { uiState } from "../core/ui-state.svelte";
import { openPreferencesWindow } from "../core/window-client";
import { gitStore } from "../git/git-store.svelte";
import { switchable } from "../git/git-summary";
import { harnessStore } from "../harness/harness-store.svelte";
import { t, type MessageKey } from "../i18n/i18n.svelte";
import { backgroundLabel, newTabOptions } from "../layout/new-tab-options.svelte";
import type { TileNode } from "../layout/split-tree";
import { sessionFolder, workspaceStore } from "../layout/workspace-store.svelte";
import { preferencePages, preferenceTree } from "../preferences/preference-sections";
import { statusBarCustomize } from "../statusbar/customize.svelte";
import { tabGroupsStore } from "../tab-groups/tab-groups-store.svelte";
import { clearConsole, copySelection, focusedHasSelection, focusedTerminal, pasteClipboard, selectAll } from "../terminal/terminal-clipboard";
import { keepAwakeSession } from "../titlebar/keep-awake-session.svelte";
import { worktreeStore } from "../worktree/worktree-store.svelte";
import type { AiSessionStatus } from "../ai-mode/classifier";
import type { Command } from "./commands";

/**
 * The palette's commands of each feature: what its panel, its menu or its
 * button does. Each function lists only what can be done right now.
 */

/** A run that couldn't start is told where the agent or the team is listed,
 * as when it's started from there. */
function runFailed(of: { agentId?: string; projectId?: string }, panelProject: string, reason: unknown): void {
  agentsStore.showForProject(panelProject);
  uiRequests.ask({ kind: "runError", ...of, text: String(reason) });
}

function runTeam(id: string, rehearsal: boolean): void {
  agentsStore
    .runProject(id, rehearsal)
    .then((run) => {
      const agent = agentsStore.localAgents.find((candidate) => candidate.id === run.agentId);
      workspaceStore.openAgentRun(run.agentId, run.id, agent?.name ?? "");
    })
    .catch((reason) => runFailed({ projectId: id }, id, reason));
}

export function teamCommands(): Command[] {
  const commands: Command[] = [];
  for (const team of agentsStore.teams) {
    const { id, name } = team;
    commands.push({
      id: `teams.open.${id}`,
      group: "agents",
      label: t("commands.openTeam", { name }),
      run: () => workspaceStore.openProject(id, name),
    });
    if (team.entryAgentId) {
      commands.push(
        { id: `teams.run.${id}`, group: "agents", label: t("commands.runTeam", { name }), run: () => runTeam(id, false) },
        { id: `teams.rehearse.${id}`, group: "agents", label: t("commands.rehearseTeam", { name }), run: () => runTeam(id, true) },
      );
    }
    if (agentsStore.localAgents.some((agent) => agent.projectId === id && agentsStore.isRunning(agent.id))) {
      commands.push({
        id: `teams.stop.${id}`,
        group: "agents",
        label: t("commands.stopTeam", { name }),
        run: () => void agentsStore.stopProject(id).catch((reason) => runFailed({ projectId: id }, id, reason)),
      });
    }
  }
  return commands;
}

/** The user's own agents; the ones an orchestration or a board made are
 * reached from there. */
export function agentCommands(): Command[] {
  const commands: Command[] = [
    {
      id: "agents.import",
      group: "agents",
      label: t("commands.importAgents"),
      run: () => {
        agentsStore.showForProject("");
        uiRequests.ask({ kind: "importAgents" });
      },
    },
  ];
  for (const agent of agentsStore.localAgents) {
    const { id, name } = agent;
    const failed = (reason: unknown) => runFailed({ agentId: id }, agent.projectId, reason);
    const last = agentsStore.lastRun[id];
    commands.push(
      agentsStore.isRunning(id)
        ? {
            id: `agents.stop.${id}`,
            group: "agents",
            label: t("commands.stopAgent", { name }),
            run: () => void agentsStore.stop(id).catch(failed),
          }
        : {
            id: `agents.run.${id}`,
            group: "agents",
            label: t("commands.runAgent", { name }),
            run: () =>
              void agentsStore
                .run(agent)
                .then((run) => workspaceStore.openAgentRun(id, run.id, name))
                .catch(failed),
          },
      {
        id: `agents.edit.${id}`,
        group: "agents",
        label: t("commands.editAgent", { name }),
        run: () => uiState.openAgentWizard(agent, false),
      },
    );
    if (last) {
      commands.push({
        id: `agents.runs.${id}`,
        group: "agents",
        label: t("commands.agentRuns", { name }),
        run: () => workspaceStore.openAgentRun(id, last.id, name),
      });
    }
  }
  return commands;
}

export function orchestrationCommands(): Command[] {
  const commands: Command[] = [
    {
      id: "orchestration.new",
      group: "agents",
      label: t("commands.newOrchestration"),
      run: () => uiState.openOrchestrationDialog(),
    },
  ];
  for (const { id, name, status } of orchestrationStore.all) {
    const open = () => workspaceStore.openOrchestration(id, name);
    commands.push({ id: `orchestration.open.${id}`, group: "agents", label: t("commands.openOrchestration", { name }), run: open });
    if (status === "running") {
      commands.push({
        id: `orchestration.stop.${id}`,
        group: "agents",
        label: t("commands.stopOrchestration", { name }),
        // If it can't be stopped, its tab shows it's still at it.
        run: () => void orchestrationStore.stop(id).catch(open),
      });
    }
  }
  return commands;
}

/** The group's bubble, to name it: in the middle, under the palette's place. */
function nameGroup(groupId: string): void {
  tabGroupsStore.openEditor(groupId, window.innerWidth / 2 - 130, 80);
}

export function tabGroupCommands(sessionId: string | null): Command[] {
  const commands: Command[] = [
    {
      id: "tabGroups.new",
      group: "tabs",
      label: t("commands.newTabGroup"),
      run: () => {
        tabGroupsStore.setOpen(true);
        nameGroup(tabGroupsStore.create());
      },
    },
  ];
  const current = sessionId ? (workspaceStore.focusedSession?.groupId ?? null) : null;
  if (sessionId) {
    commands.push({
      id: "tabGroups.addToNew",
      group: "tabs",
      label: t("commands.tabToNewGroup"),
      run: () => nameGroup(tabGroupsStore.create([sessionId])),
    });
    if (current) {
      commands.push({
        id: "tabGroups.remove",
        group: "tabs",
        label: t("commands.tabOutOfGroup"),
        run: () => tabGroupsStore.assign(sessionId, null),
      });
    }
  }
  for (const group of tabGroupsStore.groups) {
    const name = group.name || t("tabGroups.unnamed");
    const first = tabGroupsStore.liveTabs.get(group.id)?.[0];
    commands.push(
      first
        ? {
            id: `tabGroups.go.${group.id}`,
            group: "tabs",
            label: t("commands.goToTabGroup", { name }),
            run: () => {
              if (tabGroupsStore.byId.get(group.id)?.collapsed) tabGroupsStore.toggleCollapsed(group.id);
              tabGroupsStore.focusTab(first.session.id);
            },
          }
        : {
            id: `tabGroups.reopen.${group.id}`,
            group: "tabs",
            label: t("commands.reopenTabGroup", { name }),
            run: () => tabGroupsStore.reopen(group.id),
          },
    );
    if (sessionId && group.id !== current) {
      commands.push({
        id: `tabGroups.add.${group.id}`,
        group: "tabs",
        label: t("commands.tabToGroup", { name }),
        run: () => tabGroupsStore.assign(sessionId, group.id),
      });
    }
  }
  return commands;
}

/** What the "˅" menu of the focused tile offers. */
export function newTabCommands(tile: TileNode): Command[] {
  const commands: Command[] = [];
  const active = tile.sessions.find((session) => session.id === tile.activeSessionId);
  for (const shell of newTabOptions.shells) {
    commands.push({
      id: `tabs.shell.${shell.id}`,
      group: "tabs",
      label: t("commands.newTabWith", { shell: shell.display_name }),
      run: () =>
        void workspaceStore.addTab(
          tile.id,
          shell.path,
          resolveShellArgs(shell.id, shell.args, appConfigStore.psreadlineMenuComplete),
          shell.display_name,
          active ? sessionFolder(active) : undefined,
        ),
    });
  }
  for (const kept of newTabOptions.background) {
    const label = backgroundLabel(kept);
    commands.push({
      id: `tabs.background.${kept.id}`,
      group: "tabs",
      label: t("commands.recoverConsole", { name: label }),
      run: () => workspaceStore.attachTab(tile.id, kept.id, label, kept.cwd ?? undefined),
    });
  }
  const zellij = newTabOptions.zellij;
  if (zellij) {
    const open = (args: string[], title: string) => void workspaceStore.addTab(tile.id, zellij.path, args, title);
    commands.push({ id: "tabs.zellij", group: "tabs", label: t("commands.newZellij"), run: () => open([], t("tabs.zellij")) });
    for (const { name } of zellij.sessions) {
      commands.push({
        id: `tabs.zellij.${name}`,
        group: "tabs",
        label: t("commands.openZellij", { name }),
        run: () => open(["attach", name], `${t("tabs.zellij")} · ${name}`),
      });
    }
  }
  const worktree = active ? worktreeStore.forFolder(sessionFolder(active)) : undefined;
  if (worktree?.ours) {
    commands.push({
      id: "tabs.finishWorktree",
      group: "tabs",
      label: t("commands.finishWorktree"),
      run: () => worktreeStore.openFinish({ path: worktree.path }),
    });
  }
  if (newTabOptions.tailscale) {
    commands.push({
      id: "tabs.remote",
      group: "tabs",
      label: t("commands.connectComputer"),
      run: () => uiState.openRemoteConnect(tile.id),
    });
  }
  return commands;
}

export function consoleCommands(): Command[] {
  if (!focusedTerminal()) return [];
  const commands: Command[] = [];
  if (focusedHasSelection()) {
    commands.push({ id: "console.copy", group: "console", label: t("commands.consoleCopy"), shortcut: "copy", run: () => void copySelection() });
  }
  commands.push(
    { id: "console.paste", group: "console", label: t("commands.consolePaste"), shortcut: "paste", run: () => void pasteClipboard() },
    { id: "console.selectAll", group: "console", label: t("commands.consoleSelectAll"), shortcut: "selectAll", run: selectAll },
    { id: "console.clear", group: "console", label: t("commands.consoleClear"), run: clearConsole },
  );
  return commands;
}

/** For a repository with no other Git action going on. */
export function gitExtraCommands(): Command[] {
  const commands: Command[] = [
    {
      id: "git.newBranch",
      group: "git",
      label: t("commands.gitNewBranch"),
      run: () => {
        gitStore.setOpen(true);
        uiRequests.ask({ kind: "newBranch" });
      },
    },
  ];
  if (gitStore.counts.total > 0) {
    commands.push({ id: "git.stash", group: "git", label: t("commands.gitStash"), run: () => void gitStore.run({ kind: "stashPush" }) });
  }
  if ((gitStore.snapshot?.stashCount ?? 0) > 0) {
    commands.push({ id: "git.stashPop", group: "git", label: t("commands.gitStashPop"), run: () => void gitStore.run({ kind: "stashPop" }) });
  }
  for (const branch of switchable(gitStore.branches)) {
    commands.push({
      id: `git.switch.${branch.name}`,
      group: "git",
      label: t("commands.gitSwitch", { name: branch.name }),
      run: () => void gitStore.switchTo(branch),
    });
  }
  return commands;
}

/** They act on the repository of the tab in focus, once the panel has it. */
export function harnessCommands(): Command[] {
  const session = workspaceStore.focusedSession;
  if (!session || !sessionFolder(session)) return [];
  const commands: Command[] = [
    {
      id: "harness.review",
      group: "agents",
      label: t("commands.harnessReview"),
      run: () =>
        void harnessStore.showHere().then((ready) => {
          if (ready && (harnessStore.status === "draft" || harnessStore.status === "pending")) void harnessStore.startReview();
        }),
    },
  ];
  const engine = aiEngine.value;
  if (!engine || harnessStore.assist) return commands;
  const assisted = (start: () => Promise<void>, possible = () => true) =>
    void harnessStore.showHere().then((ready) => {
      if (!ready) return;
      uiRequests.ask({ kind: "harnessAssist" });
      if (possible()) void start();
    });
  commands.push(
    {
      id: "harness.propose",
      group: "agents",
      label: t("commands.harnessPropose"),
      run: () => assisted(() => harnessStore.propose(engine)),
    },
    {
      id: "harness.unify",
      group: "agents",
      label: t("commands.harnessUnify"),
      // With fewer than two files there's nothing to unify: the section says so.
      run: () =>
        assisted(
          () => harnessStore.unify(engine),
          () => (harnessStore.saved?.instructionFiles.length ?? 0) >= 2,
        ),
    },
  );
  return commands;
}

const AI_LISTS: { status: AiSessionStatus; label: MessageKey; shortcut: ShortcutAction }[] = [
  { status: "running", label: "aiMode.status.running", shortcut: "aiRunning" },
  { status: "awaiting", label: "aiMode.status.awaiting", shortcut: "aiAwaiting" },
  { status: "error", label: "aiMode.status.error", shortcut: "aiError" },
  { status: "finished", label: "aiMode.status.finished", shortcut: "aiFinished" },
];

export function aiListCommands(): Command[] {
  return AI_LISTS.map(({ status, label, shortcut }) => ({
    id: `aiMode.list.${status}`,
    group: "aiMode",
    label: t("commands.aiList", { status: t(label), n: String(aiStatusStore.counts[status]) }),
    shortcut,
    run: () => uiRequests.ask({ kind: "aiList", status }),
  }));
}

export function preferenceCommands(): Command[] {
  return preferencePages(preferenceTree(newTabOptions.agentClis)).map(({ id, path }) => ({
    id: `preferences.${id}`,
    group: "app",
    label: t("commands.preferencesPage", { page: path }),
    run: () => void openPreferencesWindow(id),
  }));
}

export function appCommands(): Command[] {
  const commands: Command[] = [];
  const remote = newTabOptions.remoteEnabled;
  // On only with Tailscale up, as its button has it; off always.
  if (remote || newTabOptions.tailscale) {
    commands.push({
      id: "app.remoteAccess",
      group: "app",
      label: t(remote ? "commands.remoteAccessOff" : "commands.remoteAccessOn"),
      run: () => uiRequests.ask({ kind: "remoteAccess", on: !remote }),
    });
  }
  commands.push(
    {
      id: "app.keepAwake",
      group: "app",
      label: t(keepAwakeSession.state.active ? "commands.keepAwakeOff" : "commands.keepAwakeOn"),
      run: () => uiRequests.ask({ kind: "keepAwake" }),
    },
    { id: "app.statusBar", group: "app", label: t("commands.customizeStatusBar"), run: () => statusBarCustomize.start() },
    { id: "app.updates", group: "app", label: t("updates.check"), run: () => uiState.openUpdates() },
    { id: "app.about", group: "app", label: t("about.open"), run: () => uiState.openAbout() },
    { id: "app.quit", group: "app", label: t("commands.quit"), run: () => void requestQuit() },
  );
  return commands;
}
