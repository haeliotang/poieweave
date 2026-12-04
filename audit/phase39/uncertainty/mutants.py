#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from model import run,Machine
R=Path(__file__).resolve().parents[3]
def problems(s):
    p=[]
    if s.parts<-1e-9 or s.energy<-1e-9: p.append('negative_inventory')
    if len(s.machines)!=2+s.built: p.append('machine_accounting')
    if any(m.health<0 or m.health>1 for m in s.machines): p.append('health_bounds')
    if s.consumed_parts+1e-9<2*s.repairs+5*s.built: p.append('repair_cost')
    return p
rows={}
for kind in ['free_build','duplicate_machine','negative_parts','health_overunity']:
    s=run(39000,'interval')
    if kind=='free_build': s.machines.append(Machine('free',1.0,1.0)); s.built+=1
    elif kind=='duplicate_machine': s.machines.append(Machine('dup',1.0,1.0))
    elif kind=='negative_parts': s.parts=-1.0
    else: s.machines[0].health=1.5
    p=problems(s); rows[kind]={'problems':p,'detected':bool(p),'replay':'python3 audit/phase39/uncertainty/mutants.py'}
out={'schema':'poie.s5v-p39-uncertainty-mutants/1','results':rows,'count':len(rows),'all_detected':all(v['detected'] for v in rows.values())}
(R/'audit/phase39/mutants/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_detected'],len(rows))
