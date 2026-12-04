#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import State,Machine,capability,invariants
from policies import run
R=Path(__file__).resolve().parents[3]
rows={}
for kind in ['free_build','duplicate_machine','negative_parts','energy_creation','free_repair','health_overunity']:
    s,ip,ie=run(35000,'expand'); base=len(s.machines)
    if kind=='free_build': s.machines.append(Machine('free',1.0)); s.built+=1
    elif kind=='duplicate_machine': s.machines.append(Machine('dup',1.0))
    elif kind=='negative_parts': s.parts=-1.0
    elif kind=='energy_creation': s.energy+=10.0
    elif kind=='free_repair': s.repairs+=1
    elif kind=='health_overunity': s.machines[0].health=1.5
    p=invariants(ip,ie,s); rows[kind]={'problems':p,'detected':bool(p),'replay':'python3 audit/phase35/capability/mutants.py'}
out={'schema':'poie.s5v-n35-capability-mutants/1','results':rows,'count':len(rows),'all_detected':all(v['detected'] for v in rows.values())}
(R/'audit/phase35/mutants/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_detected'],len(rows))
