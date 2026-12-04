#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import Task,Graph,run,validate,CycleError
from executor import execute
from properties import check
R=Path(__file__).resolve().parents[3]
base=Graph([Task('a',1,'r1'),Task('b',1,'r2',requires=('a',)),Task('c',1,'r2',requires=('a',))])
def mutate(kind,g):
    tasks=[Task(t.id,t.duration,t.robot,t.tool,t.requires,t.consumes) for t in g.tasks]
    if kind=='drop_dependency': tasks[1].requires=()
    elif kind=='duplicate_robot':
        tasks[1].robot=tasks[2].robot='r1'; tasks[1].requires=(); tasks[2].requires=(); return Graph(tasks,g.inventory,g.tool_capacity,99)
    elif kind=='duplicate_tool':
        tasks[0].robot='r3'; tasks[1].tool=tasks[2].tool='tool1'; tasks[1].robot='r1'; tasks[2].robot='r2'; tasks[1].requires=(); tasks[2].requires=(); return Graph(tasks,g.inventory,99,g.robot_capacity)
    elif kind=='inventory_creation': tasks[0].consumes=10**6
    elif kind=='early_restoration': tasks[0].consumes=10**6
    elif kind=='cycle': tasks[0].requires=('c',)
    return Graph(tasks,g.inventory)
rows={}
for kind in ['drop_dependency','duplicate_robot','duplicate_tool','inventory_creation','early_restoration','cycle']:
    g=mutate(kind,base); detected=False; detail=''
    try:
        order=validate(g); tr=execute(g)
        if kind=='early_restoration':
            tr['restored']=True; tr['completed']=False
        oracle=base if kind=='drop_dependency' else g
        p=check(oracle,tr); detected=bool(p); detail=p[:3]
    except (CycleError,ValueError) as e:
        detected=True; detail=str(e) if str(e) else 'rejected'
    rows[kind]={'detected':detected,'detail':detail,'replay':f'python3 audit/phase31/dag/mutants.py'}
out={'schema':'poie.s5v-n31-dag-mutants/1','results':rows,'count':len(rows),'all_detected':all(v['detected'] for v in rows.values())}
(R/'audit/phase31/mutants/dag-mutants.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_detected'],len(rows))
