#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 45 against audit/iccr3/round45/PREREG.md: score45.py RESULTS_DIR"""
import json
import sys
from pathlib import Path

import mutate

EQUIVALENT = {"trunc:497:25:compare0", "trunc:497:29:const", "trunc:497:13:arith", "__init__:54:35:const",
              "research:164:8:drop", "begin:210:16:drop", "strike:464:39:const"}
REGISTERED = Path(__file__).resolve().parents[1] / "round45/MUTANTS.txt"


def main():
    out = Path(sys.argv[1])
    networks, verify, causality, traced, crashes, tamper, mutants, reduction = (
        json.loads((out / f"{name}.json").read_text())
        for name in ("networks", "verify-networks", "causality", "verify-causality", "crashes", "tamper", "mutants", "reduction"))
    tools = causality["without_lathe"] + causality["without_assembler"]
    material = causality["without_material"]
    survivors = set(mutants["survivors"])
    checks = {
        "A1 1000 networks agree": networks["cases"] == verify["checked"] == 1000 and verify["divergent"] == 0
        and networks["invariant_violations"] == 0,
        "A1 mutants as registered": list(mutants["results"]) == REGISTERED.read_text().split() == mutate.registered(),
        "A1 no false alarm": not mutants["false_alarms"],
        "A1 only equivalent mutants survive": survivors <= EQUIVALENT,
        "A2 all forgeries refused": tamper["honest"] == 200 and tamper["forged"] >= 50 and not tamper["misjudged"],
        "A3 every crash recovered": crashes["injected"] == crashes["recovered_exactly"] == 200 and not crashes["failures"],
        "A3 every damage refused": crashes["damaged_journals"] == crashes["damage_refused"] == 200,
        "A4 controls reach generation 4": len(causality["control"]) == 12 and min(causality["control"].values()) >= 4,
        "A4 no toolless successor": all(r["max_generation"] <= r["parent_generation"] for r in tools),
        "A4 no immaterial successor": all(r["max_generation"] <= r["parent_generation"] + 1 for r in material),
        "A4 service lost for good": not any(r["service_possible_at_end"] for r in tools + material),
        "A4 100 removals, all re-executed": len(tools + material) >= 100 and traced["checked"] == len(tools + material)
        and traced["divergent"] == 0,
        "A5 every counterexample replays": reduction["counterexamples"] == mutants["caught"] and not reduction["not_reproduced"],
    }
    print(json.dumps(dict(
        schema="poie.iccr3-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks,
        mutants=mutants["mutants"], caught=mutants["caught"], survivors=sorted(survivors), forged=tamper["forged"],
        consistent_if_premises_were_not_pinned=tamper["consistent_if_premises_were_not_pinned"],
        crashes=crashes["injected"], removals=len(tools + material), median_counterexample=reduction["median_after"]), indent=1))


if __name__ == "__main__":
    main()
