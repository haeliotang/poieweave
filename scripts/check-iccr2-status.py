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
for gate, status in statuses.items():
    if status.startswith("COMPLETE"):
        sys.exit(f"iccr2 status overclaim: {gate} is {status}")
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

print(f"ok iccr2 status: {len(phase_dirs)} phases, {len(derived)} nonclaims, gates PARTIAL")
