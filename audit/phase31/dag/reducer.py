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
def violates(g):
    try: return bool(check(original,execute(g)))
    except ValueError: return True
original=Graph([Task(f't{i}',1,f'r{i%3}',requires=(() if i<2 else (f't{i-2}',))) for i in range(6)])
# failing signature: dependency closure removed from t5
bad=Graph([Task(t.id,t.duration,t.robot,t.tool,(),t.consumes) for t in original.tasks],original.inventory)
assert violates(bad)
cur=[t.id for t in bad.tasks]
changed=True
while changed:
    changed=False
    for tid in list(cur):
        if tid not in cur: continue
        trial=[t.id for t in bad.tasks if t.id in cur and t.id!=tid]
        g=Graph([Task(t.id,t.duration,t.robot,t.tool,(),t.consumes) for t in bad.tasks if t.id in trial],bad.inventory)
        if trial and violates(g): cur=trial; changed=True
minimal=Graph([Task(t.id,t.duration,t.robot,t.tool,(),t.consumes) for t in bad.tasks if t.id in cur],bad.inventory)
out={'schema':'poie.s5v-n31-dag-reducer/1','original_tasks':len(original.tasks),'failing_tasks':len(bad.tasks),'minimized_tasks':len(cur),'minimized_ids':cur,'violation':check(minimal,execute(minimal)),'real_input_changed':len(cur)<len(bad.tasks),'signature_preserved':violates(minimal)}
(R/'audit/phase31/reducer/dag-reducer.json').write_text(json.dumps(out,indent=2)+'\n') if (R/'audit/phase31/reducer').exists() else None
Path(R/'audit/phase31/reducer').mkdir(parents=True,exist_ok=True); (R/'audit/phase31/reducer/dag-reducer.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['signature_preserved'],len(cur))
