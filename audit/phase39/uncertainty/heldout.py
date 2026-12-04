#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from model import run,capability
R=Path(__file__).resolve().parents[3]
rows=[]
for seed in range(39000,39064):
    interval=run(seed,'interval'); oracle=run(seed,'oracle'); noop=run(seed,'noop')
    probs=[]
    if interval.parts<-1e-9 or interval.energy<-1e-9: probs.append('negative_inventory')
    if len(interval.machines)!=2+interval.built: probs.append('machine_accounting')
    if any(m.health>1 or m.health<0 for m in interval.machines): probs.append('health_bounds')
    if interval.consumed_parts+1e-9<2*interval.repairs+5*interval.built: probs.append('repair_cost')
    if interval.consumed_energy+1e-9<interval.repairs+3*interval.built: probs.append('energy_cost')
    rows.append({'seed':seed,'interval_capacity':capability(interval),'oracle_capacity':capability(oracle),'noop_capacity':capability(noop),'repairs':interval.repairs,'problems':probs,'classification':'ACCEPTED' if not probs else 'UNRESOLVED'})
out={'schema':'poie.s5v-p39-uncertainty-heldout/1','cases':len(rows),'rows':rows,'unresolved':sum(1 for r in rows if r['classification']!='ACCEPTED'),'capacity_gap_mean':sum(r['oracle_capacity']-r['interval_capacity'] for r in rows)/len(rows)}
(R/'audit/phase39/held-out/ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'],round(out['capacity_gap_mean'],3))
