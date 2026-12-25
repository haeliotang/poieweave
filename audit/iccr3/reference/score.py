#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 44 against the thresholds in round44/PREREG.md.

score.py RESULTS_DIR   (lean|kit|kit-and-spares).json generations.json fuzz.json
                       and the matching verify-*.json written by verify_batch.py
"""
import json
import math
import sys
from pathlib import Path

root = Path(sys.argv[1])
load = lambda name: json.loads((root / name).read_text())
checks, facts = [], {}


def expect(name, ok, detail):
    checks.append(dict(check=name, ok=bool(ok), detail=detail))


STRATEGIES = ("lean", "kit", "kit-and-spares")
rows = {s: load(f"{s}.json") for s in STRATEGIES}
background = {s: [r for r in rows[s] if r["suite"] == "background"] for s in STRATEGIES}
CLASSES = ("asset_failure", "asset_destruction", "stock_loss", "reserve_loss", "energy_drought", "yield_drop",
           "wear_surge", "regen_drop")

expect("M1 32 fixed seeds, none dropped", all([r["seed"] for r in background[s]] == list(range(1, 33)) for s in STRATEGIES),
       {s: len(background[s]) for s in STRATEGIES})
survival = {s: {str(h): sum((r["first_failure"] or math.inf) > h for r in background[s]) for h in (10, 100, 1000)}
            for s in STRATEGIES}
facts["bounded_survival_without_any_missed_cycle"] = survival
expect("M2 bounded survival observed at 10/100/1000 cycles", any(survival[s]["1000"] > 0 for s in STRATEGIES), survival)
table = {}
for c in CLASSES:
    pick = lambda sort: [r for s in STRATEGIES for r in rows[s] if r["id"].startswith(f"{c}-{sort}-")]
    table[c] = dict(partial_serving_at_end=sum(r["served_at_end"] for r in pick("partial")), partial=len(pick("partial")),
                    total_not_serving=sum(not r["served_at_end"] for r in pick("total")),
                    total_proven=sum(r["irrecoverable_at"] is not None for r in pick("total")), total=len(pick("total")))
facts["classes"] = table
expect("M3 every class has recoverable and unrecovered cases",
       all(t["partial_serving_at_end"] and t["total_not_serving"] for t in table.values()), table)
failing = [r for s in STRATEGIES for r in rows[s] if r["first_failure"]]
expect("M4 every first failure has a time and a diagnosis", all(r["root_cause"] for r in failing), len(failing))
pairs = list(zip(background["lean"], background["kit-and-spares"]))
better = sum(b["served_at_end"] and not a["served_at_end"] for a, b in pairs)
worse = sum(a["served_at_end"] and not b["served_at_end"] for a, b in pairs)
p = sum(math.comb(better + worse, k) for k in range(better, better + worse + 1)) / 2 ** (better + worse)
facts["H1"] = dict(better=better, worse=worse, one_sided_p=p,
                   serving_at_end={s: sum(r["served_at_end"] for r in background[s]) for s in STRATEGIES})
expect("H1 kit-and-spares beats lean on paired seeds (p < 0.05)", p < 0.05, facts["H1"])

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
       by["enhancing"]["delivered"].get("optic", 0) >= 200 and by["enhancing-control"]["delivered"].get("optic", 0) == 0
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

fuzz = load("fuzz.json")
expect("V1 1000 random networks, zero invariant violations", fuzz["cases"] == 1000 and not fuzz["invariant_violations"], fuzz)
for name, count in (("lean", 544), ("kit", 544), ("kit-and-spares", 544), ("generations", 33), ("fuzz", 1000)):
    v = load(f"verify-{name}.json")
    expect(f"V2 reference agrees on {name}", v["verdict"] == "AGREE" and v["checked"] == count, v)
verdict = "PASS" if all(c["ok"] for c in checks) else "FAIL"
print(json.dumps(dict(schema="poie.iccr3-round44-score/1", verdict=verdict, checks=checks, facts=facts), indent=1))
sys.exit(verdict != "PASS")
