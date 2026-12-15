#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Issue v54 identity-token enforcement certificates; v54 bytes are frozen."""
from __future__ import annotations
import hashlib,json,subprocess,sys
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
INVENTORY=ROOT/"docs/research/s2-evidence-inventory.json"
V9_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v9.json"
V10_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v10.json"
V25_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v25.json"
V26_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v26.json"
V27_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v27.json"
V28_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v28.json"
V29_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v29.json"
V30_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v30.json"
V31_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v31.json"
V32_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v32.json"
V33_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v33.json"
V34_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v34.json"
V35_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v35.json"
V36_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v36.json"
V37_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v37.json"
V38_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v38.json"
V39_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v39.json"
V40_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v40.json"
V41_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v41.json"
V42_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v42.json"
V43_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v43.json"
V44_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v44.json"
V45_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v45.json"
V46_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v46.json"
V47_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v47.json"
V48_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v48.json"
V49_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v49.json"
V50_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v50.json"
V51_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v51.json"
V53_PRED_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v53.json"
V54_INDEX=ROOT/"docs/research/canonical-claim-certificate-index-v54.json"
N15_MANIFEST=ROOT/"audit/phase15/manifest.json"
RUNTIME=["crates/poie-viability/src/engine.rs","crates/poie-viability/src/survival.rs","crates/poie-viability/src/clock.rs","crates/poie-viability/src/closure.rs","crates/poie-viability/src/scheduler.rs","Cargo.toml","Cargo.lock"]
SEMANTICS=("canonical event engine with observed legacy semantics; explicit repair-group tasks carry optional task-level predecessors; the deterministic scheduler enforces predecessor completion and rejects unknown or cyclic dependencies; legacy run_engine outcomes unchanged; arbitrary dynamic task graphs and autonomous recovery are not implemented")
VERIFIER="poie-canonical-s2-certificate/15"
def sha(p): return hashlib.sha256((ROOT/p).read_bytes()).hexdigest()
def env(paths): return {"files":[{"path":p,"sha256":sha(p)} for p in paths]}
def replay():
 r=subprocess.run(["python3","scripts/check-experiment-replays.py"],cwd=ROOT,capture_output=True,check=False)
 if r.returncode!=0: raise SystemExit("replay failed: "+r.stdout.decode(errors="replace")[-1000:])
 out=r.stdout+r.stderr
 return {"command":"python3 scripts/check-experiment-replays.py","output_sha256":hashlib.sha256(out).hexdigest(),"exit_code":r.returncode}
def main(argv):
 inv=json.loads(INVENTORY.read_text()); claims={c["id"]:c for c in inv["claims"]}; experiments={e["experiment"]:e for e in inv["experiments"]}
 v53=json.loads(V53_PRED_INDEX.read_text()); v53map={e["claim"]:e for e in v53["certificates"]}
 rep=replay(); native={"path":"audit/phase15/manifest.json","sha256":sha("audit/phase15/manifest.json")}
 index={"schema":"poie.canonical-claim-certificate-index/54","certificates":[]}; results={}
 for claim_id in sorted(v53map):
  claim=claims[claim_id]; entry=next(e for e in experiments.values() if claim_id in e["claim_ids"])
  expname=entry["experiment"]; runner=entry["runner_binaries"][0]; models=entry["models"]; pred=v53map[claim_id]
  paths=RUNTIME+[f"crates/poie-viability/src/bin/{runner}.rs",*[f"scenarios/{m}/model.toml" for m in models],f"experiments/{expname}/expected.txt",f"experiments/{expname}/REPORT.md",f"experiments/{expname}/PREREG.md"]
  cert={"schema":"poie.canonical-s2-certificate/54","certificate_id":f"poie-s2-canonical-{claim_id.lower()}-v54","version":54,"status":"CANONICAL_ISSUED_V54","successor_classification":"EXECUTION_SEMANTIC_EXTENSION","claims":[claim_id],"claim_statement":claim["statement"],"claims_sha256":sha("docs/research/claims-ledger.zh-CN.md"),"canonical_classification":pred["classification"],"semantics":SEMANTICS + "; v54 enforces registered external identity tokens at the canonical step boundary","scope":f"model/simulation evidence only; canonical claim {claim_id}; explicit group extension does not alter legacy execution","engine":{"source":"crates/poie-viability/src/engine.rs","sha256":sha("crates/poie-viability/src/engine.rs")},"runner":{"binary":runner,"source":f"crates/poie-viability/src/bin/{runner}.rs","sha256":sha(f"crates/poie-viability/src/bin/{runner}.rs")},"experiment":{"path":f"experiments/{expname}","expected":f"experiments/{expname}/expected.txt","expected_sha256":sha(f"experiments/{expname}/expected.txt")},"models":[{"path":f"scenarios/{m}/model.toml","sha256":sha(f"scenarios/{m}/model.toml")} for m in models],"source_environment":env(paths),"native_task_resource_observatory":native,"replay":rep,"predecessor":{"path":pred["certificate"],"sha256":sha(pred["certificate"]),"relation":"EXECUTION_SEMANTIC_EXTENSION"},"verifier":VERIFIER}
  d=f"experiments/certificate-canonical-{claim_id.lower()}-v54"
  results[f"{d}/certificate.json"]=json.dumps(cert,indent=2,sort_keys=True)+"\n"
  results[f"{d}/README.md"]=f"# {cert['certificate_id']}\n\nv54 certificate for identity-token enforcement. v53 predecessor bytes are frozen.\n\n- claim: {claim_id}\n- experiment: `{expname}`\n- status: `CANONICAL_ISSUED_V54`\n- predecessor: `{pred['certificate']}`\n- native group evidence: `audit/phase15/manifest.json`\n"
  index["certificates"].append({"claim":claim_id,"certificate":f"{d}/certificate.json","experiment":expname,"classification":pred["classification"],"status":"CANONICAL_ISSUED_V54","predecessor":pred["certificate"]})
 index["summary"]={"certificates":len(index["certificates"]),"claims":sorted(e["claim"] for e in index["certificates"])}
 results[str(V54_INDEX.relative_to(ROOT))]=json.dumps(index,indent=2,sort_keys=True)+"\n"
 if "--check" in argv:
  stale=[r for r,c in results.items() if not (ROOT/r).is_file() or (ROOT/r).read_text()!=c]
  if stale: print("v54 certificates stale: "+", ".join(stale[:5]),file=sys.stderr); return 1
  print(f"ok v54 certificates: {len(index['certificates'])}"); return 0
 for rel,content in results.items():
  p=ROOT/rel; p.parent.mkdir(parents=True,exist_ok=True); p.write_text(content)
 print(f"wrote {len(index['certificates'])} v54 certificates"); return 0
if __name__=="__main__": raise SystemExit(main(sys.argv[1:]))
