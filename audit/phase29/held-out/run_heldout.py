#!/usr/bin/env python3
import json,random,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parents[3]; H=str(R/'external/fmu-n28-state/harness'); F=str(R/'external/fmu-n28-state/poie-n28-state.fmu')
sys.path.insert(0,str(R/'audit/phase29')); from oracle import expected
def run(c):
 a=[H,F,'x','1','2','7200',str(c['durations']['B']),'9000','3',str(c['task_start']),str(c['durations']['B']),str(c['failure_time']),'1',str(c['durations']['C']),str(float(c['parallel'])),str(float(c['tools'])),'1',str(c['inventory'])]
 return json.loads(subprocess.check_output(a,text=True).strip().splitlines()[-1])
def main():
 cs=[]
 for seed in range(4):
  r=random.Random(29000+seed)
  for i in range(16):
   c={'id':f's{seed}-{i}','seed':seed,'checkpoint':9000.0,'task_start':9000.0,'durations':{'B':10800.0,'C':r.choice([3600.0,10800.0])},'parallel':r.choice([False,True]),'tools':r.choice([False,True]),'inventory':r.choice([100.0,80.0]),'failure_time':r.choice([0.0,9500.0,12000.0,15000.0,21000.0,23400.0]),'horizon':72000.0}
   if i>=12: c.update(task_start=10000.0,failure_time=9500.0)
   cs.append(c)
 (R/'audit/phase29/held-out/preregister.json').write_text(json.dumps({'schema':'poie.s5v-n29-preregister/1','contracts':cs},indent=2)+'\n')
 rows=[]
 for c in cs:
  e=expected(c); a=run(c); diffs=[]
  if not e['legal']:
   checks=[('resourceRejected',1,a['resourceRejected']),('rejected',1,a['rejected'])]
  elif e['termination']=='invalidated':
   checks=[('preStartInvalidated',1,a['preStartInvalidated']),('restored',0,a['restored']),('inventoryAfterB',c['inventory'],a['inventoryAfterB'])]
  else:
   checks=[('completedB',1 if e['completedB'] else 0,a['completedB']),('completedC',1 if e['completedC'] else 0,a['completedC']),('restored',1 if e['restored'] else 0,a['restored']),('inventoryCheckpoint',e['inventory'],a['inventoryCheckpoint']),('inventoryAfterB',e['inventoryAfterB'],a['inventoryAfterB']),('inventoryAfterC',e['inventoryAfterC'],a['inventoryAfterC']),('inventoryRestoration',e['inventoryRestoration'],a['inventoryRestoration']),('dependencyReleaseTime',e['dependencyReleaseTime'],a['dependencyReleaseTime']),('appliedFailureId',e['appliedFailureId'],a['appliedFailureId']),('appliedFailureTime',e['appliedFailureTime'],a['appliedFailureTime']),('selectedTaskBTool',1 if c['tools'] else 0,a['selectedTaskBTool']),('selectedTaskCTool',1 if c['tools'] else 0,a['selectedTaskCTool'])]
   if e.get('b_started'): checks += [('taskBStart',e['B']['start'],a['taskBStart']),('taskBEnd',e['B']['end'],a['taskBEnd'])]
   if e.get('c_started'): checks += [('taskCStart',e['C']['start'],a['taskCStart']),('taskCEnd',e['C']['end'],a['taskCEnd'])]
   checks += [('survived_s',e['survived'],a['survived_s'])]
  for f,w,g in checks:
   if abs(float(w)-float(g))>1e-6: diffs.append({'field':f,'expected':w,'actual':g})
  if not e['legal']:
   cls='REJECTED' if not diffs else 'UNRESOLVED'
  elif e['termination']=='invalidated': cls='REJECTED' if not diffs else 'UNRESOLVED'
  else: cls='ACCEPTED' if not diffs else 'UNRESOLVED'
  rows.append({'input':c,'expected':e,'actual':a,'first_divergence':diffs[0] if diffs else None,'differences':diffs,'classification':cls})
 counts={k:sum(1 for x in rows if x['classification']==k) for k in ('ACCEPTED','REJECTED','UNRESOLVED','NOT_REPRESENTABLE')}
 out={'schema':'poie.s5v-n29-adjudication/1','seeds':[29000,29001,29002,29003],'cases':len(rows),'counts':counts,'unexplained_critical_divergence':sum(1 for x in rows if x['classification']=='ACCEPTED' and x['differences']),'rows':rows}
 (R/'audit/phase29/held-out/ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(counts,out['unexplained_critical_divergence'])
if __name__=='__main__': main()
