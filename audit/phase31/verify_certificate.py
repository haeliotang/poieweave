#!/usr/bin/env python3
import hashlib,json,os,pathlib,shlex
R=pathlib.Path(__file__).resolve().parents[2]
CERT='audit/phase31/N31_EXTERNAL_VALIDATION_CERTIFICATE.json'; MANIFEST='audit/phase31/expected-n31.json'
def sha(p): return hashlib.sha256((R/p).read_bytes()).hexdigest()
def load(p): return json.loads((R/p).read_text())
def verify(cert):
    m=load(MANIFEST); p=[]
    if sha(CERT)!=m['certificate_sha256']: p.append('CERT_HASH')
    if cert.get('canonical_version')!='v24': p.append('VERSION')
    if cert['inputs']!=m['inputs']: p.append('INPUTS')
    if cert['claims']!=m['claims']: p.append('CLAIMS')
    if cert['limitations']!=m['limitations']: p.append('LIMITATIONS')
    if cert['replay']!=m['replay']: p.append('REPLAY_SPEC')
    try:
        c=load('audit/phase31/held-out/dag-crosscheck.json'); b=load('audit/phase31/held-out/bounded-bridge.json'); s=load('audit/phase31/held-out/scale.json'); mu=load('audit/phase31/mutants/dag-mutants.json'); rd=load('audit/phase31/reducer/dag-reducer.json'); f=load('audit/phase31/federation-port-stability.json')
        if c['unresolved']!=0 or c['cases']<128: p.append('CROSSCHECK')
        if b['unresolved']!=0 or b['cases']!=64: p.append('BRIDGE')
        if not s['rows'][-1]['trace_equal'] or s['verified_max_tasks']!=64: p.append('SCALE')
        if not mu['all_detected'] or mu['count']!=6: p.append('MUTANTS')
        if not rd['signature_preserved'] or not rd['real_input_changed']: p.append('REDUCER')
        if not f['all_passed'] or f['successes']!=20: p.append('FEDERATION')
    except Exception as e: p.append('EVIDENCE_MISSING')
    for cmd in cert['replay']:
        if any(ch in cmd for ch in ';|&<>$`\n'): p.append('REPLAY_SHELL'); continue
        toks=shlex.split(cmd)
        if not toks or pathlib.Path(toks[-1]).is_absolute(): p.append('REPLAY_PATH'); continue
        script=next((t for t in toks[1:] if t.endswith('.py')),None)
        if toks[0] in ('python3','python') and (script is None or not (R/script).exists()): p.append('REPLAY')
    return p
def main():
    p=verify(load(CERT)); print(json.dumps({'problems':p,'valid':not p})); return 0 if not p else 1
if __name__=='__main__': raise SystemExit(main())
