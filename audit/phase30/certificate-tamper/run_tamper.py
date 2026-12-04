#!/usr/bin/env python3
import copy,json,sys
from pathlib import Path
R=Path(__file__).resolve().parents[3]; sys.path.insert(0,str(R/'audit/phase30')); from verify_certificate import load,verify
base=load('audit/phase30/N30_EXTERNAL_VALIDATION_CERTIFICATE.json')
mutations={
 'CLAIM_DOWNGRADE':lambda c:c['claims'].__setitem__('replay_execution','NOT ESTABLISHED'),
 'LIMITATION_REMOVED':lambda c:c.__setitem__('limitations',[]),
 'VERSION_CHANGE':lambda c:c.__setitem__('canonical_version','v25'),
 'PREDECESSOR_REMOVED':lambda c:c['inputs'].pop('audit/phase29/N29_EXTERNAL_VALIDATION_CERTIFICATE.json'),
 'REPLAY_NONEXEC':lambda c:c['replay'].append('python3 audit/phase30/replay/results.json'),
 'REPLAY_EMPTY':lambda c:c.__setitem__('replay',[]),
 'HASH_TAMPER':lambda c:c['inputs'].__setitem__('audit/phase30/replay/results.json','0'*64),
 'EVIDENCE_PATH_SWAP':lambda c:c['inputs'].__setitem__('audit/phase30/replay/results.json',c['inputs'].pop('audit/phase30/flaky/federation-flaky.json')),
}
results={}
for name,fn in mutations.items():
 c=copy.deepcopy(base); fn(c); p=verify(c); results[name]={'problems':p,'rejected':bool(p)}
out={'schema':'poie.s5v-n30-cert-semantic-tamper/1','results':results,'all_rejected':all(v['rejected'] for v in results.values())}
(R/'audit/phase30/certificate-tamper/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_rejected'],len(results))
