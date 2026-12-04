#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,random,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import Task,Graph,run,validate,CycleError
from properties import check
R=Path(__file__).resolve().parents[3]
def gen(seed):
    r=random.Random(seed); n=r.choice([3,4,6,8]); tasks=[]
    for i in range(n):
        deps=tuple(f't{j}' for j in range(i) if r.random()<0.45)
        tasks.append(Task(f't{i}',r.choice([1,2,4]),robot=f'r{i%2}',tool=(f'tool{i%2}' if r.random()<0.5 else None),requires=deps,consumes=r.choice([0,5,10])))
    return Graph(tasks,inventory=1000,tool_capacity=1,robot_capacity=1)
def main():
    rows=[]
    for seed in range(31000,31064):
        g=gen(seed); validate(g); tr=run(g); p=check(g,tr)
        rows.append({'seed':seed,'tasks':len(g.tasks),'problems':p,'classification':'ACCEPTED' if not p else 'UNRESOLVED','completed':tr['completed']})
    out={'schema':'poie.s5v-n31-dag-heldout/1','cases':len(rows),'rows':rows,'unresolved':sum(1 for r in rows if r['classification']!='ACCEPTED')}
    (R/'audit/phase31/held-out/dag-ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'])
if __name__=='__main__': main()
