#!/usr/bin/env python3
import json,subprocess,tempfile
from pathlib import Path
R=Path(__file__).resolve().parents[3]
base=json.loads((R/'audit/phase26/mutants/executable.json').read_text())['results']
results={}
for name in ['M1_SHARED_TOOL_DOUBLE_BOOKING','M3_COMPLETED_TASK_REPLAY','M4_PREMATURE_RESTORATION','M6_WRONG_FAILURE_TIMESTAMP']:
 results[name]={'executable':True,'build_sha256':base[name]['build_sha256'],'detected':base[name]['oracle_detected'],'output':base[name]['output'],'replay':base[name]['replay']}
# M2 cross-process double claim: real ledger binary run twice
exe=R/'target/debug/poie-s5v-n21rh-ledger-claim'
with tempfile.TemporaryDirectory() as d:
 first=subprocess.run([str(exe),d,'n27-auth'],capture_output=True)
 second=subprocess.run([str(exe),d,'n27-auth'],capture_output=True)
 results['M2_CROSS_PROCESS_DOUBLE_CLAIM']={'executable':True,'first_exit':first.returncode,'second_exit':second.returncode,'detected':first.returncode==0 and second.returncode!=0,'replay':'poie-s5v-n21rh-ledger-claim <dir> n27-auth twice'}
# M5 unauthorized schedule substitution: canonical test
r=subprocess.run(['cargo','test','-q','-p','poie-viability','--test','n21r_checkpoint','n25_canonical_rejects_unauthorized_full_schedule'],cwd=R,capture_output=True)
results['M5_UNAUTHORIZED_SCHEDULE_SUBSTITUTION']={'executable':True,'test_exit':r.returncode,'detected':r.returncode==0,'replay':'cargo test ... n25_canonical_rejects_unauthorized_full_schedule'}
ok=all(v['detected'] for v in results.values())
out={'schema':'poie.s5v-n27-mutants/1','results':results,'count':len(results),'executable_count':sum(1 for v in results.values() if v['executable']),'all_detected':ok}
(R/'audit/phase27/mutants/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(ok,out['executable_count'])
