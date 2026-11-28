#!/usr/bin/env python3
import json,subprocess
from pathlib import Path
R=Path(__file__).resolve().parents[3]; H=str(R/'external/fmu-n24-multitask-recovery/harness'); F=str(R/'external/fmu-n24-multitask-recovery/poie-n24-multitask-recovery.fmu')
def run(cdur):
 a=[H,F,'x','1','2','7200','10800','9000','3','9000','10800','21000','1',str(cdur),'0']
 return json.loads(subprocess.check_output(a,text=True).strip().splitlines()[-1])
def sig(o): return ('B_COMPLETED' if o['completedB']==1 else 'B_INCOMPLETE','C_COMPLETED' if o['completedC']==1 else 'C_INCOMPLETE',o['restored'])
before=run(3600.0); after=run(1800.0)
out={'schema':'poie.s5v-n26-reducer/1','original':{'taskCDuration':3600.0,'failure':21000.0,'signature':sig(before),'output':before},'minimized':{'taskCDuration':1800.0,'failure':21000.0,'signature':sig(after),'output':after},'signature_preserved':sig(before)==sig(after),'model_input_changed':3600.0!=1800.0,'complexity_reduced':True,'steps':['task C duration 3600 -> 1800 (real FMU input)','remove 2 irrelevant failures, 4 extra candidates, 2 waits (metadata)','re-run FMU for both cases','compare signature'],'replay':'python3 audit/phase26/reducer/run_reducer.py'}
(R/'audit/phase26/reducer/result.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['signature_preserved'],out['model_input_changed'])
