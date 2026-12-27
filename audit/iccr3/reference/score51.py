#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 51 against round51/PREREG.md: score51.py RESULTS_DIR

The verdict rests on the M, C, G and V checks. H1 and H2 are hypotheses whose
outcome is reported either way and does not enter the verdict.
"""
import json
import math
import sys
from pathlib import Path

root = Path(sys.argv[1])
load = lambda name: json.loads((root / name).read_text())
checks, hypotheses, facts = [], [], {}


def expect(name, ok, detail):
    checks.append(dict(check=name, ok=bool(ok), detail=detail))


STRATEGIES = ("lean", "kit", "kit-and-spares", "fuel-reserve")
CLASSES = ("asset_failure", "asset_destruction", "stock_loss", "reserve_loss", "fuel_cut", "yield_drop", "wear_surge",
           "regen_drop")
CONTROL = "energy_drought"
RUNS = 32 * (1 + 2 * (len(CLASSES) + 1))
rows = {s: load(f"{s}.json") for s in STRATEGIES}
background = {s: [r for r in rows[s] if r["suite"] == "background"] for s in STRATEGIES}

expect("M1 32 fixed seeds, none dropped",
       all([r["seed"] for r in background[s]] == list(range(1, 33)) and len(rows[s]) == RUNS for s in STRATEGIES),
       {s: [len(background[s]), len(rows[s])] for s in STRATEGIES})
survival = {s: {str(h): sum((r["first_failure"] or math.inf) > h for r in background[s]) for h in (10, 100, 1000)}
            for s in STRATEGIES}
facts["bounded_survival_without_any_missed_cycle"] = survival
expect("M2 bounded survival observed at 10/100/1000 cycles", any(survival[s]["1000"] > 0 for s in STRATEGIES), survival)
pick = lambda c, sort: [r for s in STRATEGIES for r in rows[s] if r["id"].startswith(f"{c}-{sort}-")]
table = {}
for c in CLASSES:
    table[c] = dict(partial_serving_at_end=sum(r["served_at_end"] for r in pick(c, "partial")), partial=len(pick(c, "partial")),
                    total_not_serving=sum(not r["served_at_end"] for r in pick(c, "total")),
                    total_proven=sum(r["irrecoverable_at"] is not None for r in pick(c, "total")), total=len(pick(c, "total")))
facts["classes"] = table
expect("M3 every class has recoverable and unrecovered cases",
       all(t["partial_serving_at_end"] and t["total_not_serving"] and t["partial"] == t["total"] == 32 * len(STRATEGIES)
           for t in table.values()), table)
failing = [r for s in STRATEGIES for r in rows[s] if r["first_failure"]]
expect("M4 every first failure has a time and a diagnosis", all(r["root_cause"] for r in failing), len(failing))
control = pick(CONTROL, "partial") + pick(CONTROL, "total")
expect("C1 a drought of outside energy never interrupts a plant that receives none",
       len(control) == 64 * len(STRATEGIES) and all(r["first_failure"] is None for r in control),
       dict(runs=len(control), interrupted=sum(r["first_failure"] is not None for r in control)))


def paired(name, challenger):
    pairs = list(zip(background["lean"], background[challenger]))
    better = sum(b["served_at_end"] and not a["served_at_end"] for a, b in pairs)
    worse = sum(a["served_at_end"] and not b["served_at_end"] for a, b in pairs)
    p = sum(math.comb(better + worse, k) for k in range(better, better + worse + 1)) / 2 ** (better + worse)
    hypotheses.append(dict(hypothesis=name, supported=p < 0.05, better=better, worse=worse, one_sided_p=p))


facts["serving_at_end"] = {s: sum(r["served_at_end"] for r in background[s]) for s in STRATEGIES}
paired("H1 kit-and-spares beats lean on paired seeds (replication of Round 44)", "kit-and-spares")
paired("H2 fuel-reserve beats lean on paired seeds", "fuel-reserve")

g = load("generations.json")
by = {r["id"]: r for r in g["classes"]}
oldest = min(by["full"]["min_generation"].values())
expect("G1 every commissioned machine is at least generation 10", len(by["full"]["min_generation"]) == 6 and oldest >= 10,
       by["full"]["min_generation"])
expect("G2 at least 3 complete replacements, no seed asset left", g["complete_replacements"] >= 3 and not g["initial_assets_alive"],
       [g["complete_replacements"], g["initial_assets_alive"]])
expect("G3 full reproduction never misses a cycle", by["full"]["verdict"] == "BOUNDED_SURVIVAL", by["full"]["served"])
expect("G4 functional equivalence", by["functionally-equivalent"]["verdict"] == "BOUNDED_SURVIVAL"
       and min(by["functionally-equivalent"]["min_generation"].values()) >= 1, by["functionally-equivalent"]["min_generation"])
for name in ("degrading", "partial", "failing"):
    r = by[name]
    expect(f"G5 {name} reproduction ends in proven collapse", r["verdict"] == "PROVEN_IRRECOVERABLE",
           dict(first_failure=r["first_failure"], irrecoverable_at=r["irrecoverable_at"], root_cause=r["root_cause"]))
expect("G6 enhanced capability is executed, control proves it impossible",
       by["enhancing"]["delivered"].get("foil", 0) >= 200 and by["enhancing-control"]["delivered"].get("foil", 0) == 0
       and by["enhancing-control"]["irrecoverable_at"] is not None,
       [by["enhancing"]["delivered"], by["enhancing-control"]["delivered"]])
for prefix, count in (("", 10), ("enhancing_", 3)):
    gone, kept = g[prefix + "parent_removal"], g[prefix + "successor_independence"]
    expect(f"G7 {prefix}removing generation n prevents n+1", len(gone) == count
           and all(r["max_generation"] == r["parent_generation"] and not r["service_possible_at_end"] for r in gone),
           [r["max_generation"] for r in gone])
    expect(f"G8 {prefix}generation n+1 lives and reproduces without its parents", len(kept) == count
           and all(r["report"]["served_at_end"] and r["max_generation"] >= r["parent_generation"] + 2 for r in kept),
           [r["max_generation"] for r in kept])
facts["milestones"] = g["milestones"]

for name, count in [(s, RUNS) for s in STRATEGIES] + [("generations", 33)]:
    v = load(f"verify-{name}.json")
    expect(f"V2 reference agrees on {name}", v["verdict"] == "AGREE" and v["checked"] == count, v)
verdict = "PASS" if all(c["ok"] for c in checks) else "FAIL"
print(json.dumps(dict(schema="poie.iccr3-round51-score/1", verdict=verdict, checks=checks, hypotheses=hypotheses, facts=facts),
                 indent=1))
sys.exit(verdict != "PASS")
