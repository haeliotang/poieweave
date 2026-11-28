#!/usr/bin/env python3
import hashlib,json,os,subprocess
from pathlib import Path
R=Path(__file__).resolve().parents[3]; D=R/'external/fmu-n24-multitask-recovery'; H=str(D/'harness')
mutants={
 'M1_SHARED_TOOL_DOUBLE_BOOKING':('MUT_DOUBLE_BOOK',21000.0,1),
 'M3_COMPLETED_TASK_REPLAY':('MUT_COMPLETED_REPLAY',0.0,1),
 'M4_PREMATURE_RESTORATION':('MUT_EARLY_RESTORE',21000.0,0),
 'M6_WRONG_FAILURE_TIMESTAMP':('MUT_IGNORE_FAILURE',9500.0,0),
}
results={}
for name,(macro,cf,par) in mutants.items():
 fmu=D/f'mutant-{name}.fmu'
 env=dict(os.environ,EXTRA_CFLAGS=f'-D{macro}',FMU_NAME=fmu.name)
 subprocess.run([str(D/'build_fmu.sh')],check=True,env=env,stdout=subprocess.DEVNULL)
 args=[H,str(fmu),'x','1','2','7200','10800','9000','3','10000' if macro=='MUT_IGNORE_FAILURE' else '9000','10800',str(cf),'1','3600',str(par)]
 out=json.loads(subprocess.check_output(args,text=True).strip().splitlines()[-1])
 if name.startswith('M1'):
  detected=out['taskBStart']<out['taskCEnd'] and out['taskCStart']<out['taskBEnd']
 elif name.startswith('M3'): detected=out['completedA']==0
 elif name.startswith('M4'): detected=out['restored']==1 and out['completedC']==0
 else: detected=out['preStartInvalidated']==0 and out['completed']==1
 results[name]={'macro':macro,'build_sha256':hashlib.sha256(fmu.read_bytes()).hexdigest(),'output':out,'oracle_detected':detected,'replay':f'EXTRA_CFLAGS=-D{macro} FMU_NAME={fmu.name} external/fmu-n24-multitask-recovery/build_fmu.sh && external/fmu-n24-multitask-recovery/harness {fmu.name} x 1 2 7200 10800 9000 3 9000 10800 {cf} 1 3600 {par}'}
out={'schema':'poie.s5v-n26-executable-mutants/1','results':results,'executable_count':len(results),'all_detected':all(v['oracle_detected'] for v in results.values())}
(R/'audit/phase26/mutants/executable.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_detected'],out['executable_count'])
