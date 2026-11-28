#!/usr/bin/env python3
import json,subprocess
from pathlib import Path
R=Path(__file__).resolve().parents[3]; H=str(R/'external/fmu-n28-state/harness'); F=str(R/'external/fmu-n28-state/poie-n28-state.fmu')
def run(cdur):
 a=[H,F,'x','1','2','7200','10800','9000','3','9000','10800','21000','1',str(cdur),'0','1','1','100']
 return json.loads(subprocess.check_output(a,text=True).strip().splitlines()[-1])
def sig(o): return ('B_COMPLETED' if o['completedB']==1 else 'B_INCOMPLETE','C_COMPLETED' if o['completedC']==1 else 'C_INCOMPLETE',o['restored'],o['inventoryRestoration'])
b=run(3600.0); a=run(1800.0)
out={'schema':'poie.s5v-n28-reducer/1','original':{'cdur':3600.0,'signature':sig(b),'output':b},'minimized':{'cdur':1800.0,'signature':sig(a),'output':a},'real_input_changed':3600.0!=1800.0,'signature_preserved':sig(b)==sig(a),'steps':['task C duration 3600 -> 1800 (real N28 FMU input)','re-execute FMU','compare signature and inventory']}
(R/'audit/phase28/reducer/result.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['signature_preserved'])
