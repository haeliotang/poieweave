#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import run
from executor import execute
from properties import check
import heldout
R=Path(__file__).resolve().parents[3]
rows=[]
for seed in range(31000,31128):
    g=heldout.gen(seed); a=run(g); b=execute(g)
    diff=[]
    for k in ('start','end','inventory','completed','restored'):
        if a[k]!=b[k]: diff.append(k)
    pa=check(g,a); pb=check(g,b)
    rows.append({'seed':seed,'tasks':len(g.tasks),'trace_equal':not diff,'diff_fields':diff,'reference_problems':pa,'executor_problems':pb,'classification':'ACCEPTED' if not diff and not pa and not pb else 'UNRESOLVED'})
out={'schema':'poie.s5v-n31-dag-crosscheck/1','cases':len(rows),'reference':'audit/phase31/dag/model.py','executor':'audit/phase31/dag/executor.py','rows':rows,'unresolved':sum(1 for r in rows if r['classification']!='ACCEPTED'),'max_tasks':max(r['tasks'] for r in rows)}
(R/'audit/phase31/held-out/dag-crosscheck.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'],out['max_tasks'])
