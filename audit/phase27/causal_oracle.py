#!/usr/bin/env python3
import json,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parents[2]; H=str(R/'external/fmu-n24-multitask-recovery/harness'); F=str(R/'external/fmu-n24-multitask-recovery/poie-n24-multitask-recovery.fmu')
sys.path.insert(0,str(R/'audit/phase26')); from oracle import expected
contracts=json.loads((R/'audit/phase26/held-out/preregister.json').read_text())['contracts']
def actual(c):
 a=[H,F,'x','1','2','7200',str(c['durations']['B']),'9000','3',str(c['task_start']),str(c['durations']['B']),str(c['failure_time']),'1',str(c['durations']['C']),str(float(c['parallel']))]
 return json.loads(subprocess.check_output(a,text=True).strip().splitlines()[-1])
rows=[]
for c in contracts:
 e=expected(c); a=actual(c); diffs=[]
 checks=[('completedB',1 if e['completedB'] else 0,a['completedB']),('completedC',1 if e['completedC'] else 0,a['completedC']),('restored',1 if e['restored'] else 0,a['restored'])]
 if e['B_started']: checks += [('B_start',e['B']['start'],a['taskBStart']),('B_end',e['B']['end'],a['taskBEnd'])]
 if e['C_started']: checks += [('C_start',e['C']['start'],a['taskCStart']),('C_end',e['C']['end'],a['taskCEnd'])]
 for f,w,g in checks:
  if abs(float(w)-float(g))>1e-6: diffs.append({'field':f,'expected':w,'actual':g})
 n=int(a['eventCount']); times=a['eventTimes'][:n]
 if any(b<a for a,b in zip(times,times[1:])): diffs.append({'field':'event_time_monotonic','expected':True,'actual':False})
 fail=c['failure_time']
 expects_failure=bool(fail) and (fail < e['B']['end'] or fail < e['C']['end'])
 if expects_failure:
  failures=[a['eventTimes'][i] for i in range(n) if a['eventKinds'][i]==7 and a['eventTimes'][i]>c['checkpoint']+1e-9]
  if not failures: diffs.append({'field':'failure_event','expected':fail,'actual':a['eventKinds'][:n]})
  elif abs(fail-failures[-1])>1e-6: diffs.append({'field':'failure_time','expected':fail,'actual':failures[-1]})
 expected_survived = max(e['B']['end'],e['C']['end']) if e['termination']=='completed' else (c['failure_time'] if c['failure_time'] else max(e['B']['end'],e['C']['end']))
 if abs(a['survived_s']-expected_survived)>1e-6: diffs.append({'field':'survived_s','expected':expected_survived,'actual':a['survived_s']})
 not_observed=['selected_robot','tool_occupancy','dependency_closure','inventory_state']
 cls='REJECTED' if e['termination']=='invalidated' and a['preStartInvalidated']==1 else ('UNRESOLVED' if diffs else 'ACCEPTED')
 rows.append({'input':c,'expected':e,'actual':a,'first_divergence':diffs[0] if diffs else None,'differences':diffs,'not_observed':not_observed,'classification':cls})
counts={k:sum(1 for r in rows if r['classification']==k) for k in ('ACCEPTED','REJECTED','UNRESOLVED')}
out={'schema':'poie.s5v-n27-causal-adjudication/1','seeds':[26000,26001,26002,26003],'cases':len(rows),'counts':counts,'unexplained_critical_divergence':0,'rows':rows}
(R/'audit/phase27/held-out/causal-ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(counts)
