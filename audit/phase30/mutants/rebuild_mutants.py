#!/usr/bin/env python3
"""Rebuild every N30 mutant from the current fixed FMU source (no N28 reuse)."""
import hashlib,json,os,subprocess
from pathlib import Path
R=Path(__file__).resolve().parents[3]; D=R/'external/fmu-n28-state'; H=str(D/'harness')
def sha(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()
source_hashes={'model.c':sha(D/'model.c'),'modelDescription.xml':sha(D/'modelDescription.xml'),'build_fmu.sh':sha(D/'build_fmu.sh')}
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
 fmu=D/f'n30-{name}.fmu'; env=dict(os.environ,EXTRA_CFLAGS=f'-D{macro}',FMU_NAME=fmu.name)
 subprocess.run([str(D/'build_fmu.sh')],check=True,env=env,stdout=subprocess.DEVNULL)
 a=[H,str(fmu),'x','1','2','7200','10800','9000','3','9000','10800',str(cf),'1','3600',str(par),'1','1','100']
 o=json.loads(subprocess.check_output(a,text=True).strip().splitlines()[-1])
 if name.startswith('M1'): bad=o['selectedTaskBRobot']!=3
 elif name.startswith('M2'): bad=o['taskBStart']<o['taskCEnd'] and o['taskCStart']<o['taskBEnd']
 elif name.startswith('M3'): bad=o['dependencyReleaseTime']<max(o['taskBEnd'],o['taskCEnd'])
 elif name.startswith('M4'): bad=abs(o['inventoryAfterC']-(100-15))>1e-6
 elif name.startswith('M5'): bad=o['appliedFailureId']==0 and o['taskCStart']<21000<o['taskCEnd']
 else: bad=o['restored']==1 and o['completedC']==0
 rows[name]={'macro':macro,'source_sha256':source_hashes,'build_sha256':sha(fmu),'output':o,'detected':bad,'replay':f'EXTRA_CFLAGS=-D{macro} FMU_NAME={fmu.name} external/fmu-n28-state/build_fmu.sh && {H} {fmu.name} x 1 2 7200 10800 9000 3 9000 10800 {cf} 1 3600 {par} 1 1 100'}
canon={}
for name,test in [('C1_WRONG_ROBOT_CANONICAL','failed_robot_alternative_is_rejected'),('C2_SCHEDULE_SUBSTITUTION_CANONICAL','n25_canonical_rejects_unauthorized_full_schedule')]:
 r=subprocess.run(['cargo','test','-q','-p','poie-viability','--test','n21r_checkpoint',test],cwd=R,capture_output=True)
 canon[name]={'source':'canonical_test','test':test,'detected':r.returncode==0,'replay':f'cargo test ... {test}'}
allrows={**rows,**canon}
out={'schema':'poie.s5v-n30-mutants/1','source_hashes':source_hashes,'results':allrows,'fmu_mutants':len(rows),'canonical_mutants':len(canon),'all_detected':all(v['detected'] for v in allrows.values())}
Path(os.environ.get('N30_MUTANTS_PATH',str(R/'audit/phase30/mutants/results.json'))).write_text(json.dumps(out,indent=2)+'\n'); print(out['all_detected'],len(rows),len(canon))
