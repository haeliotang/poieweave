#!/usr/bin/env python3
import hashlib,json,pathlib
R=pathlib.Path(__file__).resolve().parents[2]
c=json.loads((R/'audit/phase26/N26_EXTERNAL_VALIDATION_CERTIFICATE.json').read_text()); bad=[]
hist=json.loads((R/'audit/phase27/historical/n26-input-hashes.json').read_text())['sha256']
for p,h in c['inputs'].items():
 cur=hashlib.sha256((R/p).read_bytes()).hexdigest()
 if cur!=h and hist.get(p)!=h: bad.append(p)
if bad: print('N26 cert FAIL',bad[:5]); raise SystemExit(1)
print('ok N26 external certificate')
