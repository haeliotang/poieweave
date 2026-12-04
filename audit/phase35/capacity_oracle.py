#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent capacity-aware DAG scheduler oracle."""
def schedule(tasks,resources,capacities):
    if any(c<=0 for c in capacities): return {'ok':False,'error':'InvalidCapacity'}
    intervals={r:[] for r in resources}; end={}; start={}; order=[]
    while len(order)<len(tasks):
        ready=[i for i,t in enumerate(tasks) if i not in start and all(p in end for p in t['predecessors'])]
        if not ready: return {'ok':False,'error':'DependencyCycle'}
        i=min(ready); t=tasks[i]; s=max([0.0]+[end[p] for p in t['predecessors']])
        e=s+t['duration_s']
        while True:
            blocked=None
            for r in t['resources']:
                cap=capacities[resources.index(r)]
                ov=[iv for iv in intervals[r] if iv[0]<e-1e-9 and s<iv[1]-1e-9]
                if len(ov)>=cap:
                    m=min(iv[1] for iv in ov); blocked=m if blocked is None else min(blocked,m)
            if blocked is None: break
            s=max(s+1e-6,blocked); e=s+t['duration_s']
        for r in t['resources']: intervals[r].append((s,e))
        end[i]=e; start[i]=s; order.append(i)
    return {'ok':True,'start':{tasks[i]['id']:start[i] for i in range(len(tasks))},'end':{tasks[i]['id']:end[i] for i in range(len(tasks))},'makespan_s':max(end.values()) if end else 0.0}
