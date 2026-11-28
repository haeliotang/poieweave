#!/usr/bin/env python3
import json,random,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parents[3]; H=str(R/'external/fmu-n28-state/harness'); F=str(R/'external/fmu-n28-state/poie-n28-state.fmu')
sys.path.insert(0,str(R/'audit/phase26')); from oracle import expected
def run(c):
 args=[H,F,'x','1','2','7200',str(c['durations']['B']),'9000','3',str(c['task_start']),str(c['durations']['B']),str(c['failure_time']),str(c.get('failure_target',1)),str(c['durations']['C']),str(float(c['parallel'])),str(float(c['tools'])),str(float(c['dependency'])),str(float(c['inventory']))]
 return json.loads(subprocess.check_output(args,text=True).strip().splitlines()[-1])
def main():
 contracts=[]
 for seed in range(4):
  r=random.Random(28000+seed)
  for i in range(16):
   c={'id':f's{seed}-{i}','seed':seed,'checkpoint':9000.0,'task_start':9000.0,'durations':{'B':10800.0,'C':r.choice([3600.0,10800.0])},'parallel':r.choice([False,True]),'tools':r.choice([False,True]),'dependency':r.choice([False,True]),'inventory':r.choice([100.0,80.0]),'failure_time':r.choice([0.0,9500.0,12000.0,15000.0,21000.0,23400.0]),'failure_target':1,'horizon':72000.0}
   if i>=12: c.update(task_start=10000.0,failure_time=9500.0)
   contracts.append(c)
 (R/'audit/phase28/held-out/preregister.json').write_text(json.dumps({'schema':'poie.s5v-n28-heldout-preregister/1','contracts':contracts},indent=2)+'\n')
 rows=[]
 for c in contracts:
  e=expected(c); a=run(c); diffs=[]
  checks=[('completedB',1 if e['completedB'] else 0,a['completedB']),('completedC',1 if e['completedC'] else 0,a['completedC']),('restored',1 if e['restored'] else 0,a['restored']),('selectedTaskBRobot',3,a['selectedTaskBRobot']),('selectedTaskCRobot',2,a['selectedTaskCRobot']),('selectedTaskBTool',1 if c['tools'] else 0,a['selectedTaskBTool']),('selectedTaskCTool',1 if c['tools'] else 0,a['selectedTaskCTool']),('dependencyActive',0 if e['restored'] else 1,a['dependencyActive']),('inventoryCheckpoint',c['inventory'],a['inventoryCheckpoint']),('inventoryAfterB',c['inventory']-10,a['inventoryAfterB']),('inventoryAfterC',c['inventory']-15,a['inventoryAfterC']),('inventoryRestoration',c['inventory']-15 if e['restored'] else 0,a['inventoryRestoration']),('dependencyReleaseTime',max(e['B']['end'],e['C']['end']) if e['restored'] else 0,a['dependencyReleaseTime'])]
  if e['B_started']: checks += [('taskBStart',e['B']['start'],a['taskBStart']),('taskBEnd',e['B']['end'],a['taskBEnd'])]
  if e['C_started']: checks += [('taskCStart',e['C']['start'],a['taskCStart']),('taskCEnd',e['C']['end'],a['taskCEnd'])]
  fail=c['failure_time']; applied=bool(fail) and fail<max(e['B']['end'],e['C']['end'])
  checks += [('appliedFailureId',c['failure_target'] if applied else 0,a['appliedFailureId']),('appliedFailureTime',fail if applied else 0,a['appliedFailureTime'])]
  for f,w,g in checks:
   if abs(float(w)-float(g))>1e-6: diffs.append({'field':f,'expected':w,'actual':g})
  n=int(a['eventCount']); times=a['eventTimes'][:n]
  if any(b<a for a,b in zip(times,times[1:])): diffs.append({'field':'event_time_monotonic','expected':True,'actual':False})
  cls='REJECTED' if e['termination']=='invalidated' and a['preStartInvalidated']==1 else ('UNRESOLVED' if diffs else 'ACCEPTED')
  rows.append({'input':c,'expected':e,'actual':a,'first_divergence':diffs[0] if diffs else None,'differences':diffs,'not_observed':[],'classification':cls})
 counts={k:sum(1 for x in rows if x['classification']==k) for k in ('ACCEPTED','REJECTED','UNRESOLVED','NOT_REPRESENTABLE')}
 out={'schema':'poie.s5v-n28-causal-adjudication/1','seeds':[28000,28001,28002,28003],'cases':len(rows),'counts':counts,'unexplained_critical_divergence':sum(1 for x in rows if x['classification']=='ACCEPTED' and x['differences']),'rows':rows}
 (R/'audit/phase28/held-out/ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(counts,out['unexplained_critical_divergence'])
if __name__=='__main__': main()
