#!/usr/bin/env python3
"""Execute every replay command of the frozen N29 certificate and fail closed."""
import hashlib,json,shlex,subprocess,time
from pathlib import Path
R=Path(__file__).resolve().parents[2]; CERT=R/'audit/phase29/N29_EXTERNAL_VALIDATION_CERTIFICATE.json'
def sha(p): return hashlib.sha256((R/p).read_bytes()).hexdigest()
def main():
    cert=json.loads(CERT.read_text()); cert_before=sha('audit/phase29/N29_EXTERNAL_VALIDATION_CERTIFICATE.json')
    inputs_before={p:sha(p) for p in cert['inputs']}; results=[]
    for cmd in cert['replay']:
        started=time.time()
        try:
            if any(ch in cmd for ch in ';|&<>$`\n'):
                raise ValueError('shell metacharacters are not allowed')
            argv=shlex.split(cmd)
            r=subprocess.run(argv,shell=False,cwd=R,capture_output=True,text=True,timeout=1200)
            rc=r.returncode; out=(r.stdout+r.stderr)[-2000:]
        except Exception as e:
            rc=-1; out=str(e)
        results.append({'command':cmd,'exit_code':rc,'passed':rc==0})
    inputs_after={p:sha(p) for p in cert['inputs']}
    cert_after=sha('audit/phase29/N29_EXTERNAL_VALIDATION_CERTIFICATE.json')
    unchanged=inputs_before==inputs_after and cert_before==cert_after
    ok=all(x['passed'] for x in results) and unchanged
    out={'schema':'poie.s5v-n30-replay/1','certificate':'audit/phase29/N29_EXTERNAL_VALIDATION_CERTIFICATE.json','certificate_sha256_before':cert_before,'certificate_sha256_after':cert_after,'commands':results,'all_exit_zero':all(x['passed'] for x in results),'evidence_unchanged':unchanged,'fail_closed':ok}
    (R/'audit/phase30/replay/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(json.dumps({'commands':len(results),'all_exit_zero':out['all_exit_zero'],'evidence_unchanged':unchanged,'fail_closed':ok})); return 0 if ok else 1
if __name__=='__main__': raise SystemExit(main())
