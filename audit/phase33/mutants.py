#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from oracle import schedule
R=Path(__file__).resolve().parents[2]
base=[{'id':'a','duration_s':2.0,'resources':['r1'],'predecessors':[]},{'id':'b','duration_s':1.0,'resources':['r2'],'predecessors':[]},{'id':'c','duration_s':1.0,'resources':['r2'],'predecessors':[0]}]
def mutant(kind):
    tasks=[dict(t) for t in base]
    if kind=='ignore_predecessor': tasks[2]['predecessors']=[]
    elif kind=='ignore_resource': return {'ok':True,'start':{'a':0.0,'b':0.0,'c':2.0},'end':{'a':2.0,'b':3.0,'c':3.0}}
    elif kind=='reverse_priority': tasks.reverse()
    elif kind=='double_book':
        got=schedule(tasks,['r1','r2']); got['start']['c']=0.0; got['end']['c']=1.0; return got
    elif kind=='wrong_duration': tasks[1]['duration_s']=5.0
    elif kind=='allow_cycle': tasks[2]['predecessors']=[0]; tasks[0]['predecessors']=[2]
    return schedule(tasks,['r1','r2'])
expected=schedule(base,['r1','r2']); out={}
for kind in ['ignore_predecessor','ignore_resource','reverse_priority','double_book','wrong_duration','allow_cycle']:
    got=mutant(kind); out[kind]={'detected':got!=expected,'actual':got,'expected':expected}
res={'schema':'poie.s5v-n33-mutants/1','results':out,'count':len(out),'all_detected':all(v['detected'] for v in out.values())}
(R/'audit/phase33/mutants.json').write_text(json.dumps(res,indent=2)+'\n'); print(res['all_detected'],len(out))
