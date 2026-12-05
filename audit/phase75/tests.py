#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from two_site_gate import Site,prepare,gate_claim,gate_complete
R=Path(__file__).resolve().parents[2]; rows={}
# 1. both sites claim and complete under same generation
a,b=Site(),Site(); ga=prepare(a,'t1'); gb=prepare(b,'t1')
rows['both_sites_gate_complete']={'detected': ga.get('ok') and gb.get('ok') and gate_claim(a,'t1',ga['generation'],'auth-1').get('ok') and gate_claim(b,'t1',gb['generation'],'auth-1').get('ok') and gate_complete(a,'t1',ga['generation'],'auth-1').get('ok') and gate_complete(b,'t1',gb['generation'],'auth-1').get('ok')}; a.close(); b.close()
# 2. partition secondary blocks claim fail-closed
a,b=Site(),Site(); ga=prepare(a,'t2'); gb=prepare(b,'t2'); b.reachable=False
rows['partition_blocks_claim']={'detected': gate_claim(a,'t2',ga['generation'],'auth-2').get('ok') and not gate_claim(b,'t2',gb['generation'],'auth-2').get('ok')}; a.close(); b.close()
# 3. takeover fences old generation completion
a,b=Site(),Site(); ga=prepare(a,'old'); gb=prepare(b,'old'); gate_claim(a,'old',ga['generation'],'auth-3'); gate_claim(b,'old',gb['generation'],'auth-3')
prepare(a,'new'); prepare(b,'new')
rows['takeover_fences_old_owner']={'detected': not gate_complete(a,'old',ga['generation'],'auth-3').get('ok') and not gate_complete(b,'old',gb['generation'],'auth-3').get('ok')}; a.close(); b.close()
out={'schema':'poie.s5v-p75-tcp-gate/1','results':rows,'all_passed':all(v['detected'] for v in rows.values())}
(R/'audit/phase75/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_passed'],rows)
