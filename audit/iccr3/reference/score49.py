#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 49 against audit/iccr3/round49/PREREG.md: score49.py RESULTS_DIR"""
import json
import sys
from pathlib import Path

EQUIVALENT = {"meters:73:59:const", "begin:90:8:drop", "depart:110:72:const", "execute:122:12:drop"}
REGISTERED = Path(__file__).resolve().parents[1] / "round49/MUTANTS.txt"


def main():
    out = Path(sys.argv[1])
    networks, verify, crashes, mutants = (
        json.loads((out / f"{name}.json").read_text()) for name in ("networks", "verify-networks", "crashes", "mutants"))
    seen = networks["accepted"]
    checks = {
        "L1 1000 networks agree": networks["cases"] == verify["checked"] == 1000 and verify["divergent"] == 0
        and networks["invariant_violations"] == 0,
        "L1 orders were served and withdrawn": seen["order_started"] >= 1000 and seen["order_cancelled"] >= 1000,
        "L2 mutants as registered": list(mutants["results"]) == REGISTERED.read_text().split(),
        "L2 no false alarm": not mutants["false_alarms"],
        "L2 only equivalent mutants survive": set(mutants["survivors"]) <= EQUIVALENT,
        "L3 every crash recovered": crashes["injected"] == crashes["recovered_exactly"] == 200 and not crashes["failures"],
        "L3 every damage refused": crashes["damaged_journals"] == crashes["damage_refused"] == 200,
    }
    print(json.dumps(dict(
        schema="poie.iccr3-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks,
        orders={k: seen[k] for k in ("order_placed", "order_started", "order_cancelled")},
        mutants=mutants["mutants"], caught=mutants["caught"], survivors=sorted(mutants["survivors"])), indent=1))


if __name__ == "__main__":
    main()
