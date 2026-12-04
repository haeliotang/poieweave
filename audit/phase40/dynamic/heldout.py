#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from planner import run
R=Path(__file__).resolve().parents[3]
rows=[]
for seed in range(40000,40064):
    d=run(seed,'dynamic'); s=run(seed,'static')
    probs=[]
    if d.parts<-1e-9 or d.energy<-1e-9: probs.append('negative_inventory')
    if d.repaired+s.repaired<1: probs.append('no_service')
    rows.append({'seed':seed,'dynamic_repaired':d.repaired,'static_repaired':s.repaired,'replans':d.replans,'dynamic_parts':d.parts,'dynamic_energy':d.energy,'problems':probs,'classification':'ACCEPTED' if not probs else 'UNRESOLVED'})
out={'schema':'poie.s5v-p40-dynamic-heldout/1','cases':len(rows),'rows':rows,'unresolved':sum(1 for r in rows if r['classification']!='ACCEPTED'),'dynamic_total':sum(r['dynamic_repaired'] for r in rows),'static_total':sum(r['static_repaired'] for r in rows)}
(R/'audit/phase40/held-out/ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'],out['dynamic_total'],out['static_total'])
