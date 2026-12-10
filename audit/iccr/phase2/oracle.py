#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent Python reference for ICCR structural closure and bootstrap search.

This file is a deliberately separate implementation from the Rust crate. It
does not execute production; it only checks the structural fixed point and
inclusion-minimal bootstrap candidate sets on small pre-registered cases.
"""
import json, sys

def capabilities(graph):
    caps=set()
    for inst in graph.get("equipment",[]):
        kind=graph["equipment_types"].get(inst["kind"])
        if not kind: continue
        if inst.get("verified",False) and inst.get("health",1.0)+1e-9 >= kind.get("min_health",0.0):
            caps |= set(kind.get("capabilities",[]))
    return caps

def available_equipment(graph):
    out=set()
    for inst in graph.get("equipment",[]):
        kind=graph["equipment_types"].get(inst["kind"])
        if not kind: continue
        if inst.get("verified",False) and inst.get("health",1.0)+1e-9 >= kind.get("min_health",0.0):
            out.add(inst["kind"])
    return out

def structural(graph):
    caps=capabilities(graph)
    resources=set(graph.get("initial_inventory",{}).keys())
    equipment=available_equipment(graph)
    changed=True
    while changed:
        changed=False
        for recipe in graph.get("recipes",[]):
            if not set(recipe.get("requires_equipment",[])) <= equipment:
                continue
            if not set(recipe.get("requires_capabilities",[])) <= caps:
                continue
            if not all(item["resource"] in resources for item in recipe.get("inputs",[])):
                continue
            for out in recipe.get("outputs",[])+recipe.get("waste",[]):
                if out["resource"] not in resources:
                    resources.add(out["resource"]); changed=True
            for out in recipe.get("outputs_equipment",[]):
                if out["kind"] not in equipment:
                    equipment.add(out["kind"]); changed=True
    return {"capabilities": sorted(caps), "producible_resources": sorted(resources), "producible_equipment": sorted(equipment)}

def inject(graph, candidates, subset):
    import copy
    g=copy.deepcopy(graph)
    for index in subset:
        for item in candidates[index].get("items",[]):
            if item.get("type") == "equipment":
                g.setdefault("equipment",[]).append({"id": f"bootstrap-{index}-{len(g.get('equipment',[]))}","kind":item["kind"],"health":1.0,"verified":True})
            else:
                resource=item["resource"]; amount=item.get("amount",0.0)
                g.setdefault("initial_inventory",{})[resource]=g["initial_inventory"].get(resource,0.0)+amount
    return g

def minimal_bootstraps(graph, target, candidates, max_subsets=1000000):
    feasible=[]
    count=1<<len(candidates)
    for mask in range(count):
        subset=tuple(i for i in range(len(candidates)) if mask & (1<<i))
        if any(set(known) <= set(subset) for known,_ in feasible):
            continue
        result=structural(inject(graph,candidates,subset))
        if set(target) <= set(result["capabilities"]):
            feasible.append((subset,result))
    feasible.sort(key=lambda pair: pair[0])
    return [ [candidates[i]["id"] for i in pair[0]] for pair in feasible ]

def main():
    path=sys.argv[1]
    with open(path,"r",encoding="utf-8") as handle:
        case=json.load(handle)
    graph=case["graph"]
    output={
        "closure": structural(graph),
        "bootstraps": minimal_bootstraps(graph, case.get("target_capabilities",[]), case.get("candidates",[]), case.get("max_subsets",1000000)),
    }
    json.dump(output,sys.stdout,sort_keys=True)
    print()

if __name__=="__main__":
    main()
