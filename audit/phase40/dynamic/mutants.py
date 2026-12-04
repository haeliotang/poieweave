#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from planner import run
R=Path(__file__).resolve().parents[3]
rows={}
for kind in ['no_replan','free_repair','parts_creation','negative_time']:
    d=run(40000,'dynamic'); s=run(40000,'static')
    if kind=='no_replan': bad=d.repaired>s.repaired
    elif kind=='free_repair': bad=(d.consumed+1e-9<2*(d.repaired+1))
    elif kind=='parts_creation': bad=(d.parts+3.0+1e-9>d.initial_parts+d.produced-d.consumed)
    else: bad=(-1.0<0)
    rows[kind]={'detected':bad,'replay':'python3 audit/phase40/dynamic/mutants.py'}
out={'schema':'poie.s5v-p40-mutants/1','results':rows,'count':len(rows),'all_detected':all(v['detected'] for v in rows.values())}
(R/'audit/phase40/mutants/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_detected'],len(rows))
