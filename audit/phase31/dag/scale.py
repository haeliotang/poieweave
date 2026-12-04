#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import Task,Graph,run
from executor import execute
from properties import check
R=Path(__file__).resolve().parents[3]
rows=[]
for n in [4,8,16,32,64]:
    tasks=[]
    for i in range(n):
        deps=() if i<2 else (f't{i-2}',)
        tasks.append(Task(f't{i}',1,f'r{i%4}',requires=deps,consumes=1.0))
    g=Graph(tasks,10000)
    t=time.perf_counter(); a=run(g); ta=time.perf_counter()-t
    t=time.perf_counter(); b=execute(g); tb=time.perf_counter()-t
    rows.append({'tasks':n,'reference_s':round(ta,6),'executor_s':round(tb,6),'completed':a['completed'] and b['completed'],'trace_equal':a['start']==b['start'] and a['end']==b['end'],'reference_problems':check(g,a),'executor_problems':check(g,b)})
out={'schema':'poie.s5v-n31-scalability/1','rows':rows,'verified_max_tasks':64,'conditions':'acyclic parameterized DAG, exclusive robot/tool capacity, static durations, deterministic greedy priority','undecidable':'arbitrary dynamic task graphs and unbounded resource topologies remain out of scope'}
(R/'audit/phase31/held-out/scale.json').write_text(json.dumps(out,indent=2)+'\n'); print([(r['tasks'],r['reference_s'],r['executor_s'],r['trace_equal']) for r in rows])
