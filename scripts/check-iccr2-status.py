#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STATUS = json.loads((ROOT / "audit/iccr2/STATUS.json").read_text())

GATES = {
    "gate0_unified_semantics", "gate1_native_asset_creation", "gate2_native_capability_enforcement",
    "gate3_recursive_production_planning", "gate4_native_net_expansion",
    "gate5_sustainable_industrial_reproduction", "gate6_native_virtual_ecosystem",
    "gate7_independent_semantic_verification", "gate8_scale_integration_evidence",
}
statuses = STATUS.get("gates", {})
if set(statuses) != GATES:
    sys.exit(f"iccr2 status gates mismatch: {sorted(set(statuses) ^ GATES)}")
all_complete = all(status.startswith("COMPLETE") for status in statuses.values())
if all_complete:
    if STATUS.get("final_target") != "ESTABLISHED (SCOPED)":
        sys.exit("all gates complete but final_target is not ESTABLISHED (SCOPED)")
    acceptance_path = ROOT / "audit/iccr2/phase113/ACCEPTANCE.json"
    if not acceptance_path.exists():
        sys.exit("missing final acceptance matrix audit/iccr2/phase113/ACCEPTANCE.json")
    acceptance = json.loads(acceptance_path.read_text())
    if set(acceptance.get("gates", {})) != GATES:
        sys.exit("acceptance matrix gates mismatch")
    for gate, entry in acceptance["gates"].items():
        if not entry.get("bullets"):
            sys.exit(f"acceptance matrix has no bullets for {gate}")
        for bullet in entry["bullets"]:
            if not bullet.get("evidence"):
                sys.exit(f"acceptance bullet has no evidence: {bullet}")
            for evidence in bullet["evidence"]:
                if not (ROOT / "audit/iccr2" / evidence).is_dir():
                    sys.exit(f"acceptance evidence missing: {evidence}")
    if len(acceptance.get("mandatory_acceptance", [])) < 8:
        sys.exit("acceptance matrix must cover all eight mandatory requirements")
    for item in acceptance["mandatory_acceptance"]:
        for evidence in item.get("evidence", []):
            if not (ROOT / "audit/iccr2" / evidence).is_dir():
                sys.exit(f"mandatory evidence missing: {evidence}")
else:
    if STATUS.get("final_target") != "NOT YET ACHIEVED":
        sys.exit("iccr2 status must not claim final target before gates complete")

phase_dirs = sorted(p for p in (ROOT / "audit/iccr2").glob("phase*") if (p / "CLAIMS.json").exists())
if len(phase_dirs) != STATUS.get("phase_count"):
    sys.exit(f"iccr2 phase count {len(phase_dirs)} != {STATUS.get('phase_count')}")

derived = []
for directory in phase_dirs:
    claims = json.loads((directory / "CLAIMS.json").read_text())
    for claim in claims["claims"]:
        if not claim["status"].startswith("VERIFIED"):
            derived.append(claim["id"])
if sorted(derived) != STATUS.get("nonclaims"):
    sys.exit("iccr2 nonclaims drift; regenerate STATUS.json from phase CLAIMS")

blocks = " ".join(STATUS.get("external_blocks", [])).lower()
for required in ["physical calibration", "real industrial operation", "safety certification"]:
    if required not in blocks:
        sys.exit(f"iccr2 external block missing: {required}")

# Narrative docs must stay in sync with the machine-readable status.
phase_count = STATUS.get("phase_count")
nonclaim_count = len(derived)
head = STATUS.get("certificate_head")
declaration = (ROOT / "audit/iccr2/DECLARATION.md").read_text()
final_audit = (ROOT / "audit/iccr2/FINAL-AUDIT.md").read_text()
report = (ROOT / "audit/iccr2/REPORT.md").read_text()
for name, text in [("DECLARATION", declaration), ("FINAL-AUDIT", final_audit), ("REPORT", report)]:
    if head not in text:
        sys.exit(f"iccr2 narrative {name} missing certificate head {head}")
for name, text in [("DECLARATION", declaration), ("FINAL-AUDIT", final_audit)]:
    if str(nonclaim_count) not in text:
        sys.exit(f"iccr2 narrative {name} missing nonclaim count {nonclaim_count}")
if f"phases 1–{phase_count}" not in report:
    sys.exit(f"iccr2 REPORT phase range must be phases 1–{phase_count}")
if all_complete:
    if "ESTABLISHED (SCOPED)" not in declaration or "ESTABLISHED (SCOPED)" not in final_audit:
        sys.exit("iccr2 narrative missing ESTABLISHED (SCOPED) completion verdict")
else:
    if "not yet" not in declaration.lower() or "not yet" not in final_audit.lower():
        sys.exit("iccr2 narrative must not claim final completion while gates are partial")
for gate, status in statuses.items():
    if status not in final_audit:
        sys.exit(f"iccr2 FINAL-AUDIT missing gate status {gate}: {status}")

summary = "COMPLETE (SCOPED)" if all_complete else "PARTIAL"
print(f"ok iccr2 status: {len(phase_dirs)} phases, {len(derived)} nonclaims, gates {summary}")
