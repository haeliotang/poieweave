#!/usr/bin/env python3
import copy,json,sys
from pathlib import Path
R=Path(__file__).resolve().parents[3]; sys.path.insert(0,str(R/'audit/phase31')); from verify_certificate import load,verify,CERT
base=load(CERT)
mut={
 'CLAIM':lambda c:c['claims'].__setitem__('dag_cross_implementation','NOT ESTABLISHED'),
 'LIMITATIONS':lambda c:c.__setitem__('limitations',[]),
 'VERSION':lambda c:c.__setitem__('canonical_version','v25'),
 'INPUT':lambda c:c['inputs'].pop('audit/phase31/dag/model.py'),
 'REPLAY_ADD':lambda c:c['replay'].append('python3 audit/phase31/expected-n31.json'),
 'REPLAY_EMPTY':lambda c:c.__setitem__('replay',[]),
 'HASH':lambda c:c['inputs'].__setitem__('audit/phase31/held-out/bounded-bridge.json','0'*64),
 'PATH':lambda c:c['inputs'].__setitem__('audit/phase31/dag/model.py',c['inputs'].pop('audit/phase31/dag/executor.py')),
}
res={}
for k,fn in mut.items():
 c=copy.deepcopy(base); fn(c); p=verify(c); res[k]={'problems':p,'rejected':bool(p)}
out={'schema':'poie.s5v-n31-cert-tamper/1','results':res,'all_rejected':all(v['rejected'] for v in res.values())}
(R/'audit/phase31/certificate-tamper/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_rejected'],len(res))
