#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""State-driven DAG generation with bounded replanning for repair logistics."""
from dataclasses import dataclass,field

@dataclass
class World:
    parts:float; energy:float; robots:int; failed:dict; initial_parts:float=0.0; time:float=0.0; repaired:int=0; produced:float=0.0; consumed:float=0.0; replans:int=0
    log:list=field(default_factory=list)

def build_dag(w):
    tasks=[]; preds=[]
    needed=2.0*len(w.failed)
    if w.parts+1e-9<needed:
        qty=max(3.0,needed-w.parts)
        tasks.append({'id':'produce','duration_s':2.0,'resources':['robot'],'predecessors':[]})
        preds.append('produce')
    for machine in sorted(w.failed):
        tasks.append({'id':f'repair-{machine}','duration_s':1.0,'resources':['robot'],'predecessors':list(preds)})
    return tasks

def execute(w,tasks,horizon):
    avail=0.0; end=0.0
    for task in sorted(tasks,key=lambda t:(t['predecessors'],t['id'])):
        if task['id']=='produce' and w.parts<2*len(w.failed):
            if w.energy<1 or w.time+avail+2.0>horizon: continue
            w.energy-=1; w.parts+=3; w.produced+=3; end=max(end,avail+2.0); avail=end
        elif task['id'].startswith('repair-') and w.parts>=2:
            m=task['id'][7:]
            if m in w.failed and w.time+avail+1.0<=horizon:
                w.parts-=2; w.consumed+=2; w.repaired+=1; del w.failed[m]; end=max(end,avail+1.0); avail=end
    w.time+=end

def run(seed, policy='dynamic', horizon=30.0, replan_every=4.0):
    import random
    r=random.Random(seed); failed={f'm{i}':r.uniform(0,1) for i in range(4)}; w=World(parts=r.choice([0,2,4]),energy=20.0,robots=1,failed=failed); w.initial_parts=w.parts
    arrivals={r.uniform(1,20):f'm{4+i}' for i in range(3)}
    while w.time<horizon:
        if policy=='static' and hasattr(w,'plan') and w.plan: tasks=w.plan
        else:
            tasks=build_dag(w); w.replans+=1; w.plan=tasks
        execute(w,tasks,horizon)
        for at,m in list(arrivals.items()):
            if at<=w.time and m not in w.failed: w.failed[m]=1.0; del arrivals[at]
        if not w.failed and not arrivals: break
        w.time=max(w.time,min([w.time+replan_every]+[a for a in arrivals if a>w.time]))
    return w
