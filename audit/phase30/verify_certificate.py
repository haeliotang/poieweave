#!/usr/bin/env python3
import hashlib,json,pathlib,shlex
R=pathlib.Path(__file__).resolve().parents[2]
def sha(p): return hashlib.sha256((R/p).read_bytes()).hexdigest()
def load(p): return json.loads((R/p).read_text())
def verify(cert):
    problems=[]
    for p,h in cert.get('inputs',{}).items():
        if not (R/p).exists() or sha(p)!=h: problems.append(f'HASH:{p}')
    if cert.get('canonical_version')!='v24': problems.append('VERSION')
    if 'audit/phase29/N29_EXTERNAL_VALIDATION_CERTIFICATE.json' not in cert.get('inputs',{}): problems.append('PREDECESSOR_CERT')
    lim=' '.join(cert.get('limitations',[]))
    if 'NOT S2 CANONICAL CERTIFICATE' not in lim or 'NOT INDUSTRIAL SAFETY CERTIFICATION' not in lim: problems.append('LIMITATIONS')
    try:
        rp=load('audit/phase30/replay/results.json')
        if not rp.get('fail_closed') or not rp.get('all_exit_zero') or not rp.get('evidence_unchanged'): problems.append('REPLAY')
        if len(rp.get('commands',[]))<7: problems.append('REPLAY_COUNT')
    except Exception: problems.append('REPLAY_MISSING')
    try:
        m=load('audit/phase30/mutants/results.json')
        cur={'model.c':sha('external/fmu-n28-state/model.c'),'modelDescription.xml':sha('external/fmu-n28-state/modelDescription.xml'),'build_fmu.sh':sha('external/fmu-n28-state/build_fmu.sh')}
        if m.get('source_hashes')!=cur: problems.append('MUTANT_SOURCE')
        if not m.get('all_detected') or m.get('fmu_mutants',0)<4 or m.get('canonical_mutants',0)<2: problems.append('MUTANTS')
    except Exception: problems.append('MUTANTS_MISSING')
    try:
        ct=load('audit/phase30/canonical/resource-tests.json')
        if not ct.get('all_passed') or len(ct.get('tests',{}))<3: problems.append('CANONICAL_TESTS')
    except Exception: problems.append('CANONICAL_MISSING')
    try:
        f=load('audit/phase30/flaky/federation-flaky.json')
        if 'first_failure' not in f or f.get('rerun',{}).get('status')!='success': problems.append('FLAKY_TRACKING')
    except Exception: problems.append('FLAKY_MISSING')
    claims=cert.get('claims',{})
    if not str(claims.get('replay_execution','')).startswith('VERIFIED') or not str(claims.get('canonical_resource_tests','')).startswith('VERIFIED'): problems.append('CLAIMS')
    if not cert.get('replay'): problems.append('REPLAY_MISSING')
    for cmd in cert.get('replay',[]):
        toks=shlex.split(cmd)
        if not toks: problems.append('REPLAY_EMPTY'); continue
        if toks[0] in ('python3','python'):
            script=next((t for t in toks[1:] if t.endswith('.py')),None)
            if script is None or not (R/script).exists(): problems.append(f'REPLAY:{cmd}')
        elif toks[0]=='cargo': continue
        else: problems.append(f'REPLAY_BIN:{cmd}')
    return problems
def main():
    p=verify(load('audit/phase30/N30_EXTERNAL_VALIDATION_CERTIFICATE.json')); print(json.dumps({'problems':p,'valid':not p})); return 0 if not p else 1
if __name__=='__main__': raise SystemExit(main())
