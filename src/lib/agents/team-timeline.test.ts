import { describe, expect, it } from "vitest";
import type { RunRecord } from "$lib/core/agents-client";
import { teamTimeline, flowState, type FlowSummary } from "./team-timeline";

const flow: FlowSummary = {
  id:"f", goal:"test", strategy:"pipeline", started:2, ended:0, paused:false,
  cancelled:false, budget:1, spent:0, result:null, console:true,
  steps:[{agent:"a",run:"r",state:"running",deps:[]}],
};

describe("team conversation",()=>{
  it("combines channels, free missions and flows in time order, deduplicating live events",()=>{
    const chat = {teamId:"test",batch:"one",broadcast:true,message:"Hello"};
    const base: Omit<RunRecord,"id"|"startedAt"> = {
      agentId:"a", trigger:"manual", status:"success", endedAt:5,
      summary:"", activity:"", costUsd:null, link:null, rehearsal:false,
    };
    const runs: RunRecord[] = [
      {...base,id:"lead",agentId:"a",startedAt:3, mission:{teamId:"test",objective:"Task"}},
      {...base,id:"old",startedAt:0,chat:{...chat,teamId:"another"}},
      {...base,id:"a",startedAt:1,chat,status:"running"},
      {...base,id:"b",startedAt:5,chat,status:"success"},
      {...base,id:"a",startedAt:1,chat,status:"success"},
      {...base,id:"background",startedAt:6},
    ];
    const events=teamTimeline("test",runs,[flow]);
    expect(events.map(e=>e.kind)).toEqual(["chat","flow","mission"]);
    const chatEvent=events[0];
    expect(chatEvent.kind==="chat" && chatEvent.batch.map(r=>r.status)).toEqual(["success","success"]);
  });

  it("distinguishes paused, failed, cancelled and budget-blocked work",()=>{
    expect(flowState(flow)).toBe("running");
    expect(flowState({...flow,paused:true})).toBe("paused");
    expect(flowState({...flow,cancelled:true,ended:1})).toBe("cancelled");
    expect(flowState({...flow,ended:1})).toBe("done");
    const step = flow.steps[0];
    expect(flowState({...flow,steps:[{...step,state:"failed"}]})).toBe("failed");
    expect(flowState({...flow,spent:1,steps:[{...step,state:"queued"}]})).toBe("threshold");
  });
});
