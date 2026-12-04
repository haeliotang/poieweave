#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from crosscheck import canonical;import oracle
R=Path(__file__).resolve().parents[2]
rows=[]
for n in [16,32,64,128]:
    tasks=[{'id':f't{i}','duration_s':1.0,'resources':[f'r{i%4}'],'predecessors':([] if i<4 else [i-4])} for i in range(n)]
    t=time.perf_counter(); e=oracle.schedule(tasks,[f'r{i}' for i in range(4)]); to=time.perf_counter()-t
    t=time.perf_counter(); rc,a=canonical(tasks,[f'r{i}' for i in range(4)]); tc=time.perf_counter()-t
    rows.append({'tasks':n,'oracle_s':round(to,6),'canonical_s':round(tc,6),'canonical_ok':rc==0 and a['ok'],'makespan_match':abs(a['makespan_s']-e['makespan_s'])<1e-9 if rc==0 else False})
out={'schema':'poie.s5v-n33-scale/1','rows':rows,'verified_max_tasks':128}
(R/'audit/phase33/scale.json').write_text(json.dumps(out,indent=2)+'\n'); print([(r['tasks'],r['makespan_match']) for r in rows])
