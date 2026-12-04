#!/usr/bin/env python3
import hashlib,json,os,pathlib,shlex
R=pathlib.Path(__file__).resolve().parents[2]
CERT='audit/phase30/N30_EXTERNAL_VALIDATION_CERTIFICATE.json'
MANIFEST='audit/phase31/expected-n30.json'
def sha(p): return hashlib.sha256((R/p).read_bytes()).hexdigest()
def load(p): return json.loads((R/p).read_text())
def _replay_command(cmd, problems):
    if any(ch in cmd for ch in ';|&<>$`\n'):
        problems.append(f'REPLAY_SHELL:{cmd}'); return
    toks=shlex.split(cmd)
    if not toks: problems.append('REPLAY_EMPTY'); return
    if toks[0] in ('python3','python'):
        script=next((t for t in toks[1:] if t.endswith('.py')),None)
        if script is None or pathlib.Path(script).is_absolute() or not (R/script).exists(): problems.append(f'REPLAY:{cmd}')
    elif toks[0]=='cargo': pass
    elif toks[0].startswith('external/'):
        if not (R/toks[0]).exists(): problems.append(f'REPLAY:{cmd}')
    else: problems.append(f'REPLAY_BIN:{cmd}')
def verify(cert, cert_path=CERT):
    m=load(MANIFEST); problems=[]
    if sha(cert_path)!=m['certificate_sha256']: problems.append('CERT_HASH')
    if cert.get('inputs')!=m['inputs']: problems.append('INPUTS')
    if cert.get('claims')!=m['claims']: problems.append('CLAIMS')
    if cert.get('limitations')!=m['limitations']: problems.append('LIMITATIONS')
    if cert.get('canonical_version')!='v24': problems.append('VERSION')
    if cert.get('replay')!=m['replay']: problems.append('REPLAY_SPEC')
    try:
        rp=load('audit/phase30/replay/results.json')
        if not rp.get('fail_closed') or not rp.get('all_exit_zero') or not rp.get('evidence_unchanged'): problems.append('REPLAY')
        if len(rp.get('commands',[]))!=m['expected']['replay_commands']: problems.append('REPLAY_COUNT')
    except Exception: problems.append('REPLAY_MISSING')
    try:
        mu=load(os.environ.get('N30_MUTANTS_PATH','audit/phase30/mutants/results.json'))
        cur={'model.c':sha('external/fmu-n28-state/model.c'),'modelDescription.xml':sha('external/fmu-n28-state/modelDescription.xml'),'build_fmu.sh':sha('external/fmu-n28-state/build_fmu.sh')}
        if mu.get('source_hashes')!=cur: problems.append('MUTANT_SOURCE')
        if not mu.get('all_detected') or mu.get('fmu_mutants')!=m['expected']['fmu_mutants'] or mu.get('canonical_mutants')!=m['expected']['canonical_mutants']: problems.append('MUTANTS')
    except Exception: problems.append('MUTANTS_MISSING')
    try:
        ct=load('audit/phase30/canonical/resource-tests.json')
        if not ct.get('all_passed') or len(ct.get('tests',{}))!=m['expected']['canonical_tests']: problems.append('CANONICAL_TESTS')
    except Exception: problems.append('CANONICAL_MISSING')
    try:
        f=load('audit/phase30/flaky/federation-flaky.json')
        if 'first_failure' not in f or f.get('rerun',{}).get('status')!=m['expected']['flaky_rerun']: problems.append('FLAKY_TRACKING')
    except Exception: problems.append('FLAKY_MISSING')
    for cmd in cert.get('replay',[]): _replay_command(cmd,problems)
    return problems
def main():
    p=verify(load(CERT)); print(json.dumps({'problems':p,'valid':not p})); return 0 if not p else 1
if __name__=='__main__': raise SystemExit(main())
