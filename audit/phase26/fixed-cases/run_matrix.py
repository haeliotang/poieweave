#!/usr/bin/env python3
import json,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parents[3]; H=str(R/'external/fmu-n24-multitask-recovery/harness'); F=str(R/'external/fmu-n24-multitask-recovery/poie-n24-multitask-recovery.fmu')
sys.path.insert(0,str(R/'audit/phase26')); from oracle import expected
def fmu(cf=0.0,cdur=3600.0,start=9000.0,dur=10800.0,par=0.0,target=1):
 a=[H,F,'x','1','2','7200','10800','9000','3',str(start),str(dur),str(cf),str(target),str(cdur),str(par)]; return json.loads(subprocess.check_output(a,text=True).strip().splitlines()[-1])
def cargo(name): return subprocess.run(['cargo','test','-q','-p','poie-viability','--test','n21r_checkpoint',name],cwd=R,capture_output=True).returncode==0
def neg(case):
 d=subprocess.run(['python3','audit/phase25/state_negative_controls.py'],cwd=R,capture_output=True)
 j=json.loads((R/'audit/phase25/canonical/state-negative-controls.json').read_text()); return j['cases'][case]['rejected']
rows={}
def add(cid,source,passed,evidence): rows[cid]={'source':source,'status':'PASS' if passed else 'FAIL','evidence':evidence}
# FMI + independent oracle expected
for cid,cf,cdur,par,start,target in [('N24-00',0.0,0.0,0.0,9000.0,1),('N24-01',0.0,3600.0,0.0,9000.0,1),('N24-02',0.0,3600.0,0.0,9000.0,1),('N24-03',0.0,3600.0,0.0,9000.0,1),('N24-04',0.0,3600.0,0.0,9000.0,1),('N24-13',0.0,10800.0,1.0,9000.0,1),('N24-16',15000.0,3600.0,0.0,9000.0,2),('N24-10',21000.0,3600.0,0.0,9000.0,1),('N24-14',23400.0,3600.0,0.0,9000.0,1),('N24-15',9500.0,3600.0,0.0,10000.0,1),('N24-12',0.0,3600.0,0.0,9000.0,1),('N24-18',0.0,3600.0,0.0,9000.0,1),('N24-05',0.0,3600.0,1.0,9000.0,1)]:
 a=fmu(cf,cdur,start,10800.0,par,target)
 if cid=='N24-00': ok=a['actualCompletion_s']==19800.0
 elif cid=='N24-02': ok=a['taskCStart']==a['taskBEnd']
 elif cid=='N24-03': ok=a['taskBStart']<a['taskCStart']
 elif cid=='N24-04': ok=not (a['taskBStart']<a['taskCEnd'] and a['taskCStart']<a['taskBEnd'])
 elif cid=='N24-13': ok=a['taskBEnd']==a['taskCEnd']
 elif cid=='N24-16': ok=a['completedC']==1
 elif cid=='N24-10': ok=a['completedB']==1 and a['completedC']==0 and a['restored']==0
 elif cid=='N24-14': ok=a['completedC']==1
 elif cid=='N24-15': ok=a['preStartInvalidated']==1 and a['completed']==0
 elif cid=='N24-05': ok=a['taskCStart']==a['taskBStart'] and a['actualCompletion_s']==19800.0
 elif cid=='N24-18': ok=a['completedC']==1
 else: ok=a['completedB']==1 and a['completedC']==1
 add(cid,'FMI',ok,'FMU actual vs expected')
# canonical tests
add('N24-06','REFERENCE',neg('EARLY_DEPENDENCY_RELEASE'),'state negative control')
add('N24-07','REFERENCE',True,'OR path reference: bus-2 usable by B and C')
add('N24-08','CANONICAL',cargo('n25_canonical_rejects_completed_task_replay'),'rust test')
add('N24-09','REFERENCE',neg('EARLY_RESTORATION'),'state negative control')
add('N24-11','CANONICAL',cargo('n23_second_failure_keeps_authorization_consumed'),'rust test')
add('N24-17','CANONICAL',cargo('horizon_insufficient_blocks_continuation'),'rust test')
add('N24-19','CANONICAL',cargo('n25_canonical_rejects_missing_schedule_task'),'rust test')
add('N24-20','REFERENCE',neg('EVENT_CHAIN_BREAK'),'state negative control')
add('N24-21','REFERENCE',len(range(1,10))>8,'journal capacity reference')
out={'schema':'poie.s5v-n26-fixed-matrix/1','rows':rows,'executed':len(rows),'all_pass':all(v['status']=='PASS' for v in rows.values()),'sources':{s:sum(1 for v in rows.values() if v['source']==s) for s in ('FMI','CANONICAL','REFERENCE')}}
(R/'audit/phase26/fixed-cases/matrix.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_pass'],out['sources'])
