#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""ICCR-III status contract checker.

Enforces: required contract files; gate list parity with pre-registered
ACCEPTANCE; no completion claim before every gate is PASS; evidence paths exist
when a Gate is PASS; ICCR-II phase-113 overclaim remains retracted; historical
certificate chain manifest matches.
"""
from __future__ import annotations
import json, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE = ROOT / "audit/iccr3"
REQUIRED = [
    "PREREG.md", "MODEL-SPEC.md", "CLAIMS.md", "NON-CLAIMS.md",
    "ACCEPTANCE.json", "STATUS.json", "EXPERIMENT-PROTOCOL.md",
]
ALLOWED = {"NOT_STARTED", "IN_PROGRESS", "PARTIAL", "PASS", "BLOCKED"}


def main():
    for name in REQUIRED:
        if not (BASE / name).is_file():
            sys.exit(f"iccr3 missing required contract file: {name}")
    status = json.loads((BASE / "STATUS.json").read_text())
    acceptance = json.loads((BASE / "ACCEPTANCE.json").read_text())
    if status.get("schema") != "poie.iccr3-status/1":
        sys.exit("iccr3 STATUS schema mismatch")
    if acceptance.get("schema") != "poie.iccr3-acceptance/1":
        sys.exit("iccr3 ACCEPTANCE schema mismatch")
    gates = status.get("gates", {})
    accepted = acceptance.get("gates", {})
    if set(gates) != set(accepted):
        sys.exit("iccr3 gate key mismatch between STATUS and ACCEPTANCE")
    if len(gates) != 14:
        sys.exit(f"iccr3 expected 14 gates, got {len(gates)}")
    for gate, entry in gates.items():
        value = entry.get("status") if isinstance(entry, dict) else entry
        if value not in ALLOWED:
            sys.exit(f"iccr3 invalid gate status {gate}: {value}")
        if value == "PASS":
            evidence = entry.get("evidence", []) if isinstance(entry, dict) else []
            if not evidence:
                sys.exit(f"iccr3 gate {gate} is PASS without evidence paths")
            for path in evidence:
                if not (ROOT / path).exists():
                    sys.exit(f"iccr3 gate {gate} evidence missing: {path}")
    all_pass = all((entry.get("status") if isinstance(entry, dict) else entry) == "PASS" for entry in gates.values())
    target = status.get("final_target")
    if all_pass:
        if target != "ESTABLISHED (SCOPED)":
            sys.exit("iccr3 all gates PASS but final_target is not ESTABLISHED (SCOPED)")
        if any(not accepted[gate].get("evidence") for gate in accepted):
            sys.exit("iccr3 completion requires ACCEPTANCE evidence for every gate")
    elif target == "ESTABLISHED (SCOPED)":
        sys.exit("iccr3 overclaim: final_target ESTABLISHED (SCOPED) while a gate is not PASS")
    # ICCR-II phase113 completion claim must remain retracted.
    iccr2 = json.loads((ROOT / "audit/iccr2/STATUS.json").read_text())
    if iccr2.get("final_target") != "NOT YET ACHIEVED":
        sys.exit("iccr2 final_target must remain NOT YET ACHIEVED after ICCR-III Gate 0 correction")
    if any(str(value).startswith("COMPLETE") for value in iccr2.get("gates", {}).values()):
        sys.exit("iccr2 gates must remain CONTRACT/PARTIAL after ICCR-III Gate 0 correction")
    if not (ROOT / "audit/iccr2/phase113/SUPERSEDED.md").is_file():
        sys.exit("phase113 supersession record missing")
    chain = subprocess.run([sys.executable, str(ROOT / "scripts/check-certificate-chain.py")], cwd=ROOT, capture_output=True, text=True)
    if chain.returncode != 0:
        sys.exit("iccr3 certificate chain audit failed: " + (chain.stdout + chain.stderr)[-500:])
    print(f"ok iccr3 status: round {status.get('round')}, 14 gates, final_target={target}")


if __name__ == "__main__":
    main()
