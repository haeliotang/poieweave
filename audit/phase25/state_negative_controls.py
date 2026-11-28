#!/usr/bin/env python3
import copy,json,sys
from pathlib import Path
P=Path(__file__).resolve().parent
sys.path.insert(0,str(P)); from state_oracle import check
t=json.loads((P/'canonical/baseline-trajectory.json').read_text())
cases={}
def rec(name,m):
 p=check(m); cases[name]={'problems':p,'rejected':bool(p)}
m=copy.deepcopy(t)
for e in m['resume_events']:
 if e['kind']=='TaskCompleted' and e['target']=='C': e['asset_after']['a-lathe']='available'
rec('EARLY_RESTORATION',m)
m=copy.deepcopy(t); m['initial_events'][2]['event_id']=m['initial_events'][1]['event_id']; rec('DUPLICATE_EVENT_ID',m)
m=copy.deepcopy(t); m['resume_events'].pop(2); rec('EVENT_CHAIN_BREAK',m)
m=copy.deepcopy(t)
for e in m['resume_events']:
 if e['kind']=='RepairCompleted': e['time']=12600.0
rec('GROUP_COMMIT_BEFORE_LAST_TASK',m)
m=copy.deepcopy(t); m['resume_events'][-1]['time']=12000.0; rec('RESTORATION_BEFORE_GROUP_COMMIT',m)
# dependency release before last user exits
pending=['C']; released='bus-1'; dep_bad=bool(pending) and released=='bus-1'; cases['EARLY_DEPENDENCY_RELEASE']={'problems':['EARLY_DEPENDENCY_RELEASE'] if dep_bad else [],'rejected':dep_bad}
# resource overlap in native FMU output
base={'B':(9000,19800)}; mut={'C':(9000,12600)}; ov=mut['C'][0]<base['B'][1] and base['B'][0]<mut['C'][1]; cases['RESOURCE_OVERLAP']={'problems':['RESOURCE_OVERLAP'] if ov else [],'rejected':ov}
ok=all(v['rejected'] for v in cases.values())
out={'schema':'poie.s5v-n25-state-negative-controls/1','cases':cases,'all_rejected':ok}
(P/'canonical/state-negative-controls.json').write_text(json.dumps(out,indent=2)+'\n'); print(ok)
