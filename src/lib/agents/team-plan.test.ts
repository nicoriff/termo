import { describe, expect, it } from "vitest";
import { buildStages, graph, strategies, suggest, visibleLinks } from "./team-plan";
import { PROJECT_TEMPLATES } from "./project-templates";

describe("team flows",()=>{
  it("shows parallel branches and review loops without redundant paths",()=>{
    const stages = [[],[0],[0],[1,2],[2,3],[1,2,3,4]].map(deps=>({deps}));
    expect(visibleLinks(stages)).toEqual([[],[0],[0],[1,2],[3],[4]]);
    expect(stages[5].deps).toEqual([1,2,3,4]);
  });
  for(const template of PROJECT_TEMPLATES){
    it("builds acyclic flows for "+template.id,()=>{
      const ids=template.members.map((_,i)=>String(i));
      for(const kind of strategies){
        const stages=buildStages(kind,ids,k=>k);
        expect(stages.length).toBeGreaterThan(0);
        expect(stages.length).toBeLessThanOrEqual(32);
        const {points}=graph(stages);
        stages.forEach((s,i)=>{
          expect(ids).toContain(s.agent);
          expect(s.read).toBe(true);
          for(const d of s.deps){
            expect(d).toBeLessThan(i);
            expect(points[d].x).toBeLessThan(points[i].x);
          }
        });
      }
    });
  }
  it("keeps contestants independent and appoints the lead as judge",()=>{
    const s=buildStages("competition",["lead","a","b"],k=>k);
    expect(s.map(x=>[x.agent,x.deps])).toEqual([["a",[]],["b",[]],["lead",[0,1]]]);
    expect(suggest("Comparar propuestas")).toBe("competition");
    expect(suggest("Revisar cambios")).toBe("peers");
  });
  it("feeds each debate round only the previous round",()=>{
    const s=buildStages("debate",["a","b"],k=>k,3);
    expect(s.map(x=>x.deps)).toEqual([[],[],[0,1],[0,1],[2,3],[2,3],[4,5]]);
  });
});
