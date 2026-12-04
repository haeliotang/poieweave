#!/usr/bin/env python3
import hashlib,json,pathlib,shlex,sys
R=pathlib.Path(__file__).resolve().parents[2]
def sha(p): return hashlib.sha256((R/p).read_bytes()).hexdigest()
def load(p): return json.loads((R/p).read_text())
def verify(cert):
    problems=[]
    for p,h in cert.get('inputs',{}).items():
        if not (R/p).exists() or sha(p)!=h: problems.append(f'HASH:{p}')
    if cert.get('canonical_version')!='v24': problems.append('VERSION')
    if 'docs/research/canonical-claim-certificate-index-v24.json' not in cert.get('inputs',{}): problems.append('PREDECESSOR_INDEX')
    lim=' '.join(cert.get('limitations',[]))
    if 'NOT S2 CANONICAL CERTIFICATE' not in lim or 'NOT INDUSTRIAL SAFETY CERTIFICATION' not in lim: problems.append('LIMITATIONS')
    try:
        f=load('audit/phase29/external/fmpy.json')
        if f.get('divergence_count')!=0 or not f.get('conforms'): problems.append('FMPY')
    except Exception: problems.append('FMPY_MISSING')
    try:
        h=load('audit/phase29/held-out/ledger.json')
        if h['counts'].get('UNRESOLVED')!=0 or h.get('cases',0)<64: problems.append('HELDOUT')
        if h.get('unexplained_critical_divergence')!=0: problems.append('HELDOUT_DIVERGENCE')
    except Exception: problems.append('HELDOUT_MISSING')
    try:
        m=load('audit/phase29/mutants/results.json')
        if not m.get('all_detected') or m.get('fmu_mutants',0)<4 or m.get('canonical_mutants',0)<2: problems.append('MUTANTS')
    except Exception: problems.append('MUTANTS_MISSING')
    try:
        r=load('audit/phase29/reducer/result.json')
        if not r.get('signature_preserved') or not r.get('real_input_changed'): problems.append('REDUCER')
    except Exception: problems.append('REDUCER_MISSING')
    try:
        mx=load('audit/phase29/fixed-cases/matrix.json')
        if not mx.get('all_pass') or len(mx.get('rows',{}))!=22: problems.append('MATRIX')
    except Exception: problems.append('MATRIX_MISSING')
    try:
        ct=load('audit/phase29/certificate-tamper/results.json')
        if not ct.get('all_rejected') or len(ct.get('results',{}))<8: problems.append('TAMPER_CONTROLS')
    except Exception: problems.append('TAMPER_MISSING')
    claims=cert.get('claims',{})
    if not str(claims.get('resource_causal_admissibility','')).startswith('VERIFIED') or not str(claims.get('semantic_verifier','')).startswith('VERIFIED'): problems.append('CLAIMS')
    for cmd in cert.get('replay',[]):
        toks=shlex.split(cmd)
        if not toks: problems.append('REPLAY_EMPTY'); continue
        if toks[0]=='cargo': continue
        if toks[0] in ('python3','python'):
            script=next((t for t in toks[1:] if t.endswith('.py')),None)
            if script is None or not (R/script).exists(): problems.append(f'REPLAY:{cmd}')
        elif toks[0].startswith('external/'):
            if not (R/toks[0]).exists(): problems.append(f'REPLAY:{cmd}')
        else: problems.append(f'REPLAY_BIN:{cmd}')
    if not cert.get('replay'): problems.append('REPLAY_MISSING')
    return problems
def main():
    cert=load('audit/phase29/N29_EXTERNAL_VALIDATION_CERTIFICATE.json')
    p=verify(cert); print(json.dumps({'problems':p,'valid':not p})); return 0 if not p else 1
if __name__=='__main__': raise SystemExit(main())
