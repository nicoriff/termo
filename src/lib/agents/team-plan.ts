export const strategies = ["auto","orchestrator","pipeline","swarm","peers","competition","debate","council"] as const;
export type Strategy = typeof strategies[number] | "adaptive";
export interface Adaptive {
  lead: string;
  workers: Record<string, "read"|"edit"|"run">;
  reviewer: string;
  security?: string;
  maxRounds: number;
  pauseAfterPlan: boolean;
  learn: boolean;
}
export interface Stage {
  agent: string; task: string; deps: number[]; model: string; gate: boolean; read: boolean;
  phase?: string; verdict?: string; retryAt?:number; state?: string; run?: string; result?: string; cost?: number; attempts?: number;
}
export interface Plan { adaptive?: Adaptive; strategy: Strategy; stages: Stage[]; goal: string; budget: number; isolated: boolean; card: string }
export interface Flow { console?: boolean; id: string; plan: Plan; started: number; ended: number; paused: boolean; cancelled: boolean; spent: number; folder: string; memory: string }
export interface Desk { templates: Record<string,Plan>; flows: Flow[]; notes: string; repeat: {plan: Plan; next: number; at: string} | null }

export function suggest(goal: string): Strategy {
  if (/debat|contraargument|refut/i.test(goal)) return "debate";
  if (/compar|winner|mejor opción|compet/i.test(goal)) return "competition";
  if (/consens|vote|votación/i.test(goal)) return "council";
  if (/revis|review|audit/i.test(goal)) return "peers";
  if (/paral|batch|lote/i.test(goal)) return "swarm";
  if (/etapa|then|después|paso a paso/i.test(goal)) return "pipeline";
  return "orchestrator";
}
export function stage(agent: string, task: string, deps: number[] = [], read = true): Stage {
  return {agent, task, deps, model:"", gate:false, read};
}
export type Assignment = "plan"|"work"|"synthesize"|"review"|"argue"|"judge"|"vote"|"propose"|"tally"|"slice";
export function buildStages(strategy: Strategy, agents: string[], role: (key: Assignment)=>string, rounds = 2): Stage[] {
  const [lead,...others] = agents;
  if (!lead) return [];
  if (!others.length || strategy==="pipeline") return agents.map((a,i)=>stage(a,role("work"),i?[i-1]:[]));
  const steps: Stage[]=[];
  const add=(a:string,k:Assignment,deps:number[]=[],suffix="")=> steps.push(stage(a,role(k)+suffix,deps))-1;
  if(strategy==="orchestrator" || strategy==="auto"){
    add(lead,"plan");
    const reports=others.map(a=>add(a,"work",[0]));
    add(lead,"synthesize",[0,...reports]);
  } else if(strategy==="swarm"){
    const reports=agents.map((a,i)=>add(a,"slice",[]," "+(i+1)+"/"+agents.length));
    add(lead,"synthesize",reports);
  } else {
    const voters=strategy==="competition" && agents.length>2 ? others : agents;
    let reports=voters.map(a=>add(a,"propose"));
    if(strategy==="peers") reports=voters.map((a,i)=>add(a,"review",[reports[i],reports[(i+1)%reports.length]]));
    if(strategy==="debate") for(let i=1;i<rounds;i++) reports=voters.map(a=>add(a,"argue",[...reports]));
    if(strategy==="council") reports=voters.map(a=>add(a,"vote",[...reports]));
    add(lead,strategy==="competition"?"judge":strategy==="council"?"tally":"synthesize",reports);
  }
  return steps;
}
/** Omit shortcuts in the live view when the same input is already reachable via a later stage. */
export function visibleLinks(stages: Pick<Stage,"deps">[]): number[][] {
  const upstream: Set<number>[] = [];
  return stages.map(({deps}) => {
    const indirect = new Set(deps.flatMap(d => Array.from(upstream[d] ?? [])));
    upstream.push(new Set([...deps, ...indirect]));
    return deps.filter(d => !indirect.has(d));
  });
}

export function graph(stages:Pick<Stage,"deps">[]){
  const lanes:number[]=[];
  const points:{x:number;y:number}[]=[];
  for(const s of stages){
    const column=Math.max(0,...s.deps.map(d=>1+points[d].x/224));
    const row=lanes[column]??0;
    lanes[column]=row+1;
    points.push({x:column*224,y:row*88});
  }
  const rows=Math.max(1,...lanes);
  for(const p of points) p.y+=(rows-lanes[p.x/224])*44;
  return {points,width:lanes.length*224,height:rows*88};
}
