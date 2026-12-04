#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent DAG scheduler used to adjudicate the canonical adapter."""
def schedule(tasks,resources):
    avail={r:0.0 for r in resources}; end={}; start={}; order=[]
    while len(order)<len(tasks):
        ready=[i for i,t in enumerate(tasks) if i not in start and all(p in end for p in t['predecessors'])]
        if not ready: return {'ok':False,'error':'DependencyCycle'}
        i=min(ready)
        t=tasks[i]; s=max([0.0]+[end[p] for p in t['predecessors']])
        for r in t['resources']: s=max(s,avail[r])
        e=s+t['duration_s']
        for r in t['resources']: avail[r]=e
        start[i]=s; end[i]=e; order.append(i)
    return {'ok':True,'start':{tasks[i]['id']:start[i] for i in range(len(tasks))},'end':{tasks[i]['id']:end[i] for i in range(len(tasks))},'makespan_s':max(end.values()) if end else 0.0}
