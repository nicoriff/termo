import {
  agentQuestions,
  agentRuns,
  agentsNextRuns,
  answerAgentQuestion,
  createProject,
  deleteAgent,
  deleteProject,
  exportAgents,
  exportProject,
  importAgents,
  importProject,
  type ImportReport,
  listAgents,
  listProjects,
  moveAgent,
  onAgentQuestion,
  onAgentRun,
  onAgentsChanged,
  restoreProject,
  runAgent,
  runningAgents,
  runProject,
  saveAgent,
  saveProject,
  setProjectEnabled,
  stopAgent,
  stopProject,
  type AgentSpec,
  type Project,
  type RunQuestion,
  type RunRecord,
  type RunTrigger,
} from "$lib/core/agents-client";
import { appConfigStore } from "$lib/core/app-config.svelte";
import { sidePanelStore } from "$lib/app/side-panel-store.svelte";

const COLLAPSED_KEY = "termo.agents.collapsedProjects";

/** The panel's two sections: the agents the user builds and keeps, and
 * teams designed for one job. */
export type AgentsSection = "local" | "orchestration";
const SECTION_KEY = "termo.agents.section";

function loadSection(): AgentsSection {
  try {
    return localStorage.getItem(SECTION_KEY) === "orchestration" ? "orchestration" : "local";
  } catch {
    return "local";
  }
}

function loadCollapsed(): string[] {
  try {
    const saved = JSON.parse(localStorage.getItem(COLLAPSED_KEY) ?? "[]");
    return Array.isArray(saved) ? saved.filter((id) => typeof id === "string") : [];
  } catch {
    return [];
  }
}

/** The user's agents and what each is doing, kept by the backend
 * (src-tauri/src/agents). Runs report through the `agent-run` event, so the
 * state here follows runs started from anywhere — the sidebar, the wizard's
 * test, the scheduler. */
class AgentsStore {
  agents = $state<AgentSpec[]>([]);
  projects = $state<Project[]>([]);
  /** Projects folded shut in the sidebar (remembered per computer). */
  collapsed = $state<string[]>(loadCollapsed());
  /** Each agent's current run, or its latest one. */
  lastRun = $state<Record<string, RunRecord>>({});
  /** What runs are waiting on the user to answer. */
  questions = $state<RunQuestion[]>([]);
  /** When each scheduled agent runs next on its own. */
  nextRun = $state<Record<string, number>>({});
  /** Its section of the side panel, showing. */
  get open(): boolean {
    return sidePanelStore.isShown("agents");
  }

  set open(open: boolean) {
    this.setOpen(open);
  }

  /** Which section it shows (remembered per computer). */
  section = $state<AgentsSection>(loadSection());
  /** Ticks every 30 s while the sidebar is open, for "hace 5 min" labels. */
  now = $state(Date.now());
  private started = false;

  async init(): Promise<void> {
    if (this.started) return;
    this.started = true;
    await onAgentRun((run) => {
      this.lastRun = { ...this.lastRun, [run.agentId]: run };
      // A run moves the next one.
      if (run.status !== "running") void this.refreshNextRuns();
    });
    await onAgentQuestion((question) => {
      const others = this.questions.filter((candidate) => candidate.id !== question.id);
      this.questions = question.state === "pending" ? [...others, question] : others;
    });
    // Saved or deleted from the web client: shown here too.
    await onAgentsChanged(() => {
      void this.reload();
      void this.refreshNextRuns();
    });
    this.questions = await agentQuestions().catch(() => []);
    this.agents = await listAgents().catch(() => []);
    this.projects = await listProjects().catch(() => []);
    const latest: Record<string, RunRecord> = {};
    await Promise.all(
      this.agents.map(async (agent) => {
        const [last] = await agentRuns(agent.id).catch(() => []);
        if (last) latest[agent.id] = last;
      }),
    );
    // A run marked "running" on disk but not running now was cut short by
    // the app closing; the live list is the truth.
    const live = await runningAgents().catch(() => []);
    for (const run of live) latest[run.agentId] = run;
    this.lastRun = { ...latest, ...this.lastRun };
    await this.refreshNextRuns();
  }

  /** The lists again, after the backend saved agents on its own (an
   * orchestration's team: see orchestration-store). */
  async reload(): Promise<void> {
    this.agents = await listAgents().catch(() => this.agents);
    this.projects = await listProjects().catch(() => this.projects);
  }

  /** The user's own projects: an orchestration's team shows with its
   * orchestration instead. */
  get localProjects(): Project[] {
    return this.projects.filter((project) => !project.orchestrationId && !project.kanbanId);
  }

  readonly teams = $derived(this.localProjects.filter((project) => project.isolated));
  readonly teamMemberIds = $derived.by(() => {
    const ids = new Set(this.teams.map((team) => team.id));
    return new Set(this.agents.filter((agent) => ids.has(agent.projectId)).map((agent) => agent.id));
  });
  readonly teamRunning = $derived(Object.values(this.lastRun).filter((run) =>
    run.status === "running" && this.teamMemberIds.has(run.agentId)).length);
  readonly teamQuestions = $derived(this.questions.filter((q) => this.teamMemberIds.has(q.agentId)).length);

  get teamsOpen(): boolean {
    return sidePanelStore.isShown("teams");
  }

  showTeams(): void {
    if (appConfigStore.aiModeEnabled) sidePanelStore.show("teams");
  }

  toggleTeams(): void {
    if (appConfigStore.aiModeEnabled) sidePanelStore.toggle("teams");
  }

  showForProject(id: string): void {
    if (this.teams.some((team) => team.id === id)) this.showTeams();
    else {
      this.setSection("local");
      this.setOpen(true);
    }
  }

  /** The user's own agents: not the ones an orchestration made. */
  get localAgents(): AgentSpec[] {
    const teams = new Set(this.projects.filter((project) => project.orchestrationId || project.kanbanId).map((project) => project.id));
    return teams.size === 0 ? this.agents : this.agents.filter((agent) => !teams.has(agent.projectId));
  }

  async refreshNextRuns(): Promise<void> {
    this.nextRun = await agentsNextRuns().catch(() => this.nextRun);
  }

  isRunning(agentId: string): boolean {
    return this.lastRun[agentId]?.status === "running";
  }

  /** What the agent's run is waiting on the user for, if anything. */
  questionOf(agentId: string): RunQuestion | undefined {
    return this.questions.find((question) => question.agentId === agentId);
  }

  /** False when the question wasn't waiting any more. */
  answerQuestion(questionId: string, answer: string): Promise<boolean> {
    return answerAgentQuestion(questionId, answer);
  }

  private tickSubscribers = 0;
  private timer?: ReturnType<typeof setInterval>;

  /** Keeps `now` current while the panel shows (the panel calls it as it
   * mounts); the returned function stops it. */
  tick(): () => void {
    if (this.tickSubscribers++ === 0) {
      this.now = Date.now();
      this.timer = setInterval(() => {
        this.now = Date.now();
        void this.refreshNextRuns();
      }, 30_000);
    }
    return () => {
      if (--this.tickSubscribers === 0) clearInterval(this.timer);
    };
  }

  toggle(): void {
    if (sidePanelStore.isShown("agents")) sidePanelStore.hide();
    else this.setOpen(true);
  }

  setSection(section: AgentsSection): void {
    this.section = section;
    try {
      localStorage.setItem(SECTION_KEY, section);
    } catch {
      // Only a convenience.
    }
  }

  /** A section's button: shows that section, or closes the panel when it's
   * the one already showing. */
  toggleSection(section: AgentsSection): void {
    if (this.open && this.section === section) {
      sidePanelStore.hide();
      return;
    }
    this.setSection(section);
    this.setOpen(true);
  }

  setOpen(open: boolean): void {
    // Modo IA's, like every agent feature: it doesn't open with it off.
    if (open && !appConfigStore.aiModeEnabled) return;
    if (open) sidePanelStore.show("agents");
    else sidePanelStore.close("agents");
  }

  async save(spec: AgentSpec): Promise<void> {
    this.agents = await saveAgent($state.snapshot(spec));
    void this.refreshNextRuns();
  }

  async importFrom(paths: string[]): Promise<ImportReport> {
    const [agents, report] = await importAgents(paths);
    this.agents = agents;
    void this.refreshNextRuns();
    return report;
  }

  exportTo(ids: string[], path: string): Promise<void> {
    return exportAgents(ids, path);
  }

  project(id: string): Project | undefined {
    return this.projects.find((project) => project.id === id);
  }

  agentsOf(projectId: string): AgentSpec[] {
    return this.agents.filter((agent) => agent.projectId === projectId);
  }

  toggleCollapsed(projectId: string): void {
    this.collapsed = this.collapsed.includes(projectId)
      ? this.collapsed.filter((id) => id !== projectId)
      : [...this.collapsed, projectId];
    try {
      localStorage.setItem(COLLAPSED_KEY, JSON.stringify(this.collapsed));
    } catch {
      // Only a convenience.
    }
  }

  async saveProject(project: Project): Promise<void> {
    this.projects = await saveProject($state.snapshot(project));
  }

  /** Saves a reviewed project with its agents (from a template or AI). */
  async createProject(project: Project, agents: AgentSpec[]): Promise<void> {
    [this.projects, this.agents] = await createProject($state.snapshot(project), $state.snapshot(agents));
    void this.refreshNextRuns();
  }

  async removeProject(id: string, deleteAgents: boolean): Promise<void> {
    [this.projects, this.agents] = await deleteProject(id, deleteAgents);
    void this.refreshNextRuns();
  }

  async moveAgent(agentId: string, projectId: string): Promise<void> {
    this.agents = await moveAgent(agentId, projectId);
    this.projects = await listProjects().catch(() => this.projects);
  }

  async setProjectEnabled(id: string, enabled: boolean): Promise<void> {
    this.agents = await setProjectEnabled(id, enabled);
    void this.refreshNextRuns();
  }

  runProject(id: string, rehearsal: boolean): Promise<RunRecord> {
    return runProject(id, rehearsal);
  }

  stopProject(id: string): Promise<void> {
    return stopProject(id);
  }

  exportProject(id: string, path: string): Promise<void> {
    return exportProject(id, path);
  }

  async importProject(path: string): Promise<ImportReport> {
    const [projects, agents, report] = await importProject(path);
    this.projects = projects;
    this.agents = agents;
    return report;
  }

  async restoreProject(id: string, at: number): Promise<void> {
    [this.projects, this.agents] = await restoreProject(id, at);
    void this.refreshNextRuns();
  }

  async remove(id: string): Promise<void> {
    this.agents = await deleteAgent(id);
    this.projects = await listProjects().catch(() => this.projects);
    const { [id]: _, ...rest } = this.lastRun;
    this.lastRun = rest;
  }

  async setEnabled(id: string, enabled: boolean): Promise<void> {
    const agent = this.agents.find((candidate) => candidate.id === id);
    if (agent) await this.save({ ...agent, enabled });
  }

  /** Starts a run; rejects with the backend's (translated) reason. */
  run(spec: AgentSpec, trigger: RunTrigger = "manual"): Promise<RunRecord> {
    return runAgent($state.snapshot(spec), trigger);
  }

  stop(agentId: string): Promise<void> {
    return stopAgent(agentId);
  }
}

export const agentsStore = new AgentsStore();
