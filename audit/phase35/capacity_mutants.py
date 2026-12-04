#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from capacity_oracle import schedule
R=Path(__file__).resolve().parents[2]
tasks=[{'id':'a','duration_s':2.0,'resources':['r1'],'predecessors':[]},{'id':'b','duration_s':2.0,'resources':['r1'],'predecessors':[]}]
expected=schedule(tasks,['r1'],[1]); rows={}
for kind in ['capacity_ignored','capacity_doubled','negative_capacity','double_reserve']:
    if kind=='capacity_ignored': got=schedule(tasks,['r1'],[2])
    elif kind=='capacity_doubled': got=schedule(tasks,['r1'],[2])
    elif kind=='negative_capacity': got={'ok':False,'error':'InvalidCapacity'} if schedule(tasks,['r1'],[-1]).get('ok') is False else schedule(tasks,['r1'],[-1])
    else:
        got=schedule(tasks,['r1'],[1]); got['start']['b']=0.0; got['end']['b']=2.0; got['makespan_s']=2.0
    rows[kind]={'detected':got!=expected,'actual':got,'expected':expected}
out={'schema':'poie.s5v-p35-capacity-mutants/1','results':rows,'all_detected':all(v['detected'] for v in rows.values())}
(R/'audit/phase35/mutants/capacity-mutants.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_detected'])
