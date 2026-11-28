#!/usr/bin/env python3
import hashlib,json,os,subprocess
from pathlib import Path
R=Path(__file__).resolve().parents[3]; D=R/'external/fmu-n28-state'; H=str(D/'harness')
mutants={
 'M1_WRONG_SELECTED_ROBOT':('MUT_WRONG_ROBOT',0.0,0.0),
 'M2_SHARED_TOOL_DOUBLE_BOOKING':('MUT_DOUBLE_BOOK',0.0,0.0),
 'M3_PREMATURE_DEPENDENCY_RELEASE':('MUT_EARLY_DEP',0.0,0.0),
 'M4_INVENTORY_CREATION':('MUT_INVENTORY',0.0,0.0),
 'M5_FAILURE_HISTORY_ERASURE':('MUT_ERASE_FAILURE',21000.0,0.0),
 'M6_PREMATURE_RESTORATION':('MUT_EARLY_RESTORE',21000.0,0.0),
}
rows={}
for name,(macro,cf,par) in mutants.items():
 fmu=D/f'mutant-{name}.fmu'; env=dict(os.environ,EXTRA_CFLAGS=f'-D{macro}',FMU_NAME=fmu.name)
 subprocess.run([str(D/'build_fmu.sh')],check=True,env=env,stdout=subprocess.DEVNULL)
 a=[H,str(fmu),'x','1','2','7200','10800','9000','3','9000','10800',str(cf),'1','3600',str(par),'1','1','100']
 o=json.loads(subprocess.check_output(a,text=True).strip().splitlines()[-1])
 if name.startswith('M1'): bad=o['selectedTaskBRobot']!=3
 elif name.startswith('M2'): bad=o['taskBStart']<o['taskCEnd'] and o['taskCStart']<o['taskBEnd']
 elif name.startswith('M3'): bad=o['dependencyReleaseTime']<max(o['taskBEnd'],o['taskCEnd'])
 elif name.startswith('M4'): bad=abs(o['inventoryAfterC']-(100-15))>1e-6
 elif name.startswith('M5'): bad=o['appliedFailureId']==0 and o['taskCStart']<21000<o['taskCEnd']
 else: bad=o['restored']==1 and o['completedC']==0
 rows[name]={'macro':macro,'build_sha256':hashlib.sha256(fmu.read_bytes()).hexdigest(),'output':o,'detected':bad,'replay':f'EXTRA_CFLAGS=-D{macro} FMU_NAME={fmu.name} external/fmu-n28-state/build_fmu.sh'}
# canonical runtime negatives
for name,test in [('C1_WRONG_ROBOT_CANONICAL','failed_robot_alternative_is_rejected'),('C2_SCHEDULE_SUBSTITUTION_CANONICAL','n25_canonical_rejects_unauthorized_full_schedule')]:
 r=subprocess.run(['cargo','test','-q','-p','poie-viability','--test','n21r_checkpoint',test],cwd=R,capture_output=True)
 rows[name]={'source':'canonical_test','test':test,'detected':r.returncode==0,'replay':f'cargo test ... {test}'}
ok=all(v['detected'] for v in rows.values())
out={'schema':'poie.s5v-n28-mutants/1','results':rows,'count':len(rows),'fmu_mutants':sum(1 for v in rows.values() if 'macro' in v),'canonical_mutants':sum(1 for v in rows.values() if v.get('source')=='canonical_test'),'all_detected':ok}
(R/'audit/phase28/mutants/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(ok,out['fmu_mutants'],out['canonical_mutants'])
