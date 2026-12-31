import { agentModels, type AgentEngine, type ModelOption } from "$lib/core/agents-client";

/** How long a list is taken as current: signing in or updating a CLI
 * changes it, and reading some of them runs the CLI. */
const FRESH_MS = 5 * 60_000;

const STORAGE_KEY = "termo.engineModels";

type Lists = Partial<Record<AgentEngine, ModelOption[]>>;

/** What the CLIs answered last time, to show until they answer again:
 * some take seconds. */
function remembered(): Lists {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    return Object.fromEntries(Object.entries(saved ?? {}).filter(([, list]) => Array.isArray(list)));
  } catch {
    return {};
  }
}

/** The models each engine's CLI offers, shared by what lets pick one. */
class EngineModelLists {
  /** Missing until the engine's CLI has answered once; empty when it has none. */
  lists = $state<Lists>(remembered());
  private asked = new Map<AgentEngine, number>();

  load(engine: AgentEngine): void {
    const now = Date.now();
    if (now - (this.asked.get(engine) ?? -FRESH_MS) < FRESH_MS) return;
    this.asked.set(engine, now);
    void agentModels(engine)
      .catch(() => this.lists[engine] ?? [])
      .then((list) => {
        this.lists[engine] = list;
        try {
          localStorage.setItem(STORAGE_KEY, JSON.stringify(this.lists));
        } catch {
          // Not remembered, then: asked again next time.
        }
      });
  }
}

export const engineModels = new EngineModelLists();
