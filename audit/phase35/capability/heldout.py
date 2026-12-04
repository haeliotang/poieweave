#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import capability,invariants
from policies import run
R=Path(__file__).resolve().parents[3]
rows=[]
for seed in range(35000,35064):
    base,_,_=run(seed,'noop'); rep,_,_=run(seed,'repair'); exp,ip,ie=run(seed,'expand')
    probs=invariants(ip,ie,exp)
    rows.append({'seed':seed,'noop_capacity':capability(base),'repair_capacity':capability(rep),'expand_capacity':capability(exp),'built':exp.built,'parts':exp.parts,'energy':exp.energy,'problems':probs,'classification':'ACCEPTED' if not probs and capability(exp)>=capability(rep)-1e-9 else 'UNRESOLVED'})
out={'schema':'poie.s5v-n35-capability-heldout/1','cases':len(rows),'rows':rows,'unresolved':sum(1 for r in rows if r['classification']!='ACCEPTED'),'capacity_growth_mean':sum(r['expand_capacity']-1.0 for r in rows)/len(rows)}
(R/'audit/phase35/held-out/ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'],round(out['capacity_growth_mean'],3))
