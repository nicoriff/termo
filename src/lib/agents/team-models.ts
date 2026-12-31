import type { AgentEngine, AgentSpec, ModelOption } from "$lib/core/agents-client";

/**
 * Which engine and model to suggest for each member of a new team, by what
 * it does in it. Only a suggestion: the review step shows it and the user
 * picks another.
 *
 * Pure (no runes), so it's tested in plain Node.
 */

/** How much its work asks of the model: `deep` leads, judges or reviews;
 * `balanced` builds and writes; `fast` collects and tidies up. */
export type Weight = "deep" | "balanced" | "fast";

export interface Seat {
  weight: Weight;
  /** 0: the user's own engine. 1 and 2: another one when there is one, so a
   * reviewer or a rival doesn't share the first one's blind spots. */
  engine: 0 | 1 | 2;
}

export type EngineModels = Partial<Record<AgentEngine, ModelOption[]>>;

/** The ones a second opinion is taken from. The rest may be installed and
 * not signed in, or have only what the user set up: those are only used
 * when the user prefers them. */
export const PEERS: AgentEngine[] = ["claude", "codex", "antigravity"];

/** The engines a team is spread over, the user's first. A peer counts once
 * its CLI has told which models the account has. */
export function teamEngines(preferred: AgentEngine | null, installed: AgentEngine[], models: EngineModels): AgentEngine[] {
  const peers = PEERS.filter((engine) => installed.includes(engine) && (models[engine]?.length ?? 0) > 0);
  if (!preferred) return peers;
  return [preferred, ...peers.filter((engine) => engine !== preferred)];
}

/** Each engine's families, by weight. Families rather than ids, so a new
 * version of one is suggested as soon as the CLI lists it. */
const FAMILIES: Partial<Record<AgentEngine, Record<Weight, RegExp>>> = {
  claude: { deep: /opus/, balanced: /sonnet/, fast: /haiku/ },
  codex: { deep: /-astra/, balanced: /-sol/, fast: /-luna/ },
  antigravity: { deep: /-carbon-high$/, balanced: /-neon-high$/, fast: /-hydrogen-medium$/ },
};

/** The model for a weight among the ones the CLI lists, newest first; ""
 * (the engine's default) when none is known to fit. */
export function modelFor(engine: AgentEngine, weight: Weight, options: ModelOption[] = []): string {
  const family = FAMILIES[engine]?.[weight];
  if (!family) return "";
  const fits = options.filter((model) => family.test(model.id));
  return (fits.find((model) => model.main) ?? fits[0])?.id ?? "";
}

export function suggestFor(seat: Seat, engines: AgentEngine[], models: EngineModels): { engine: AgentEngine; model: string } | null {
  if (engines.length === 0) return null;
  const engine = engines[seat.engine % engines.length];
  return { engine, model: modelFor(engine, seat.weight, models[engine]) };
}

/** The seats of a team that comes from no template (AI drafted it), read off
 * how its members are wired. */
export function inferSeats(agents: AgentSpec[], entryId: string): Map<string, Seat> {
  return new Map(agents.map((agent) => [agent.id, inferSeat(agent, entryId)]));
}

function inferSeat(agent: AgentSpec, entryId: string): Seat {
  // It hands work out to several: it leads.
  if (agent.collaboration.contacts.length > 1) return { weight: "deep", engine: 0 };
  // Changes nothing and comes after somebody's work: it checks it.
  if (agent.autonomy === "read" && agent.triggers.after) return { weight: "deep", engine: 1 };
  if (agent.autonomy === "read" && agent.triggers.schedule) return { weight: "fast", engine: 0 };
  return { weight: "balanced", engine: agent.autonomy === "read" && agent.id !== entryId ? 1 : 0 };
}
