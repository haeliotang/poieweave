#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 56 against audit/iccr3/round56/PREREG.md.

  score56.py RESULTS_DIR WORK_DIR KERNEL_BINARY ROUND54_RESULTS

Every world of the two planes is attacked from both sides: a certificate that
no schedule can go on, and a search for one that does. Both kinds are checked
by the implementation that did not make them.
"""
import hashlib
import json
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction as F
from pathlib import Path

import rate_ref

HERE = Path(__file__).resolve().parent
FLEETS = {
    "shop": [["solar", 3], ["miner", 1], ["furnace", 1], ["gauge", 1], ["lathe", 2], ["assembler", 2]],
    "plant": [["welder", 2], ["boiler", 3], ["rig", 1], ["still", 1], ["furnace", 1], ["mill", 1]],
}
ROUNDS = [(period, mend) for period in (1000, 2000) for mend in (20, 30, 10, 0)]
MOST = 400
TWIN_TICKS = 2000
AUDIT_TICKS = 20_000


def ask(*command):
    """(parsed output or None, what was said on failure)."""
    done = subprocess.run([str(c) for c in command], capture_output=True, text=True)
    return (json.loads(done.stdout), "") if done.returncode == 0 else (None, (done.stderr + done.stdout).strip())


def reference(*args):
    return ask(sys.executable, HERE / "sustain_ref.py", *args)


def spoil(bound):
    """Certificates that must be refused."""
    lower = dict(bound, bound=str(F(bound["bound"]) * F(99, 100) - F(1, 10**6)))
    less = dict(bound, once=str(F(bound["once"]) - 1))
    row = next(iter(bound["dual"]), None)
    negative = dict(bound, dual=dict(bound["dual"], **{row: "-1"})) if row else None
    return [lower, less] + ([negative] if negative else [])


def bounded(at, run):
    spec = json.loads((at / "spec.json").read_text())
    bound = rate_ref.bound(spec)
    if bound["bound"] is None:
        return dict(bound=None)
    (at / "bound.json").write_text(json.dumps(bound))
    checked, why = ask(run, "sustain", "rate-check", at / "spec.json", at / "bound.json")
    caught = 0
    for i, bad in enumerate(spoil(bound)):
        (at / f"spoilt{i}.json").write_text(json.dumps(bad))
        caught += ask(run, "sustain", "rate-check", at / "spec.json", at / f"spoilt{i}.json")[0] is None
    return dict(bound=bound["bound"], once=bound["once"], proven=bool(checked and checked["attained"]), why=why,
                spoilt=len(spoil(bound)), caught=caught)


def world(at, base, run):
    """One world of a plane."""
    out, spec = bounded(at, run), at / "spec.json"
    for period, mend in ROUNDS:
        plan = dict(site=base, service="serve", serves=1, fleet=FLEETS[base], period=period, mend_pct=mend,
                    energy_floor=4000 if base == "plant" else 0)
        (at / "round.json").write_text(json.dumps(plan))
        found, why = ask(run, "sustain", "renew", spec, at / "round.json", MOST)
        if found is None:
            raise RuntimeError(f"{at.name}: {why}")
        if found["lasso"]:
            break
    else:
        return at.name, out
    lasso = at / "lasso.json"
    lasso.write_text(json.dumps(found["lasso"]))
    mine, why = ask(run, "sustain", "check", spec, lasso, 3)
    theirs, why_not = reference("check", spec, lasso, 3)
    twins = [ask(run, "sustain", "twin", spec, lasso, TWIN_TICKS, seed, "free")[0] for seed in (1, 2, 3)]
    poor = ask(run, "sustain", "twin", spec, lasso, TWIN_TICKS, 1, "every")[0]
    audit = ask(run, "sustain", "rate-audit", spec, lasso, AUDIT_TICKS)[0]
    out["lasso"] = dict(
        period=period, mend_pct=mend, rounds_before=found["rounds_before"], rounds_in_cycle=found["rounds_in_cycle"],
        sha256=hashlib.sha256(json.dumps(found["lasso"], sort_keys=True).encode()).hexdigest(), proof=mine,
        agreed=mine is not None and mine == theirs, why=why or why_not,
        twins_alike=all(t and t["difference"] is None and t["compared"] == TWIN_TICKS for t in twins),
        poor_twin_differs=bool(poor and poor["difference"]),
        audit_ticks=audit["ticks"], audit_broken=audit["broken"])
    return at.name, out


def verdict(row):
    refuted, alive = row["proven"] and F(row["bound"]) == 0, "lasso" in row and row["lasso"]["agreed"]
    return "BOTH" if refuted and alive else "UNSUSTAINABLE" if refuted else "SUSTAINABLE" if alive else "UNDECIDED"


def rate(proof):
    return F(proof["units_per_lap"], proof["lap_ticks"])


def plane(rows):
    """verdicts by (life, other parameter), as a table of letters."""
    cells, where = {}, {}
    for name, row in rows.items():
        _, life, power, good = name.split("-")
        cells[int(life[1:]), int(power[1:]) if int(good[1:]) == 100 and name.startswith("plant") else int(good[1:])] = verdict(row)
    others = sorted({o for _, o in cells})
    for other in others:
        by = {life: cells[life, other] for life, o in sorted(cells) if o == other}
        no = [life for life, v in by.items() if v == "UNSUSTAINABLE"]
        yes = [life for life, v in by.items() if v == "SUSTAINABLE"]
        where[other] = dict(refuted_up_to=max(no, default=None), sustained_from=min(yes, default=None),
                            in_order=not no or not yes or max(no) < min(yes))
    table = {f"{life:03}": "".join({"UNSUSTAINABLE": "0", "SUSTAINABLE": "S", "UNDECIDED": ".", "BOTH": "!"}.get(cells.get((life, o)), " ") for o in others)
             for life in sorted({life for life, _ in cells})}
    return dict(other_axis=others, by_life=table, critical_life=where)


def careless(work, run):
    """Lassos whose stocks do not fall while a carried fraction does."""
    out = []
    for period, mend in ((1000, 30), (2000, 20)):
        at = work / "careless" / f"{period}"
        at.mkdir(parents=True, exist_ok=True)
        (spec, ) = (work / "drift").glob("*/spec.json")
        (at / "spec.json").write_text(spec.read_text())
        (at / "round.json").write_text(json.dumps(dict(site="shop", service="serve", serves=1, fleet=FLEETS["shop"],
                                                       period=period, mend_pct=mend, energy_floor=0)))
        found, _ = ask(run, "sustain", "renew", at / "spec.json", at / "round.json", 300, "careless")
        if not found or not found["lasso"]:
            continue
        (at / "lasso.json").write_text(json.dumps(found["lasso"]))
        args = ("check", at / "spec.json", at / "lasso.json", 1)
        ran = ask(run, "sustain", "endure", at / "spec.json", at / "lasso.json", 50)[0]
        out.append(dict(refused_by_both=ask(run, "sustain", *args)[0] is None and reference(*args)[0] is None,
                        laps=ran["laps"], refusal=ran["refusal"]))
    return out


def main():
    results, work, run, old = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3], Path(sys.argv[4])
    known = {name: json.loads((old / f"{name}.json").read_text()) for name in ("grid", "cases")}
    known["lean"] = json.loads((results / "lean.json").read_text())
    with ThreadPoolExecutor(max_workers=6) as pool:
        planes = {}
        for base in ("shop", "plant"):
            paths = sorted(p.parent for p in (work / base).glob("*/spec.json"))
            planes[base] = dict(pool.map(lambda at: world(at, base, run), paths))
        small = {name: dict(zip(sorted(worlds), pool.map(lambda n: bounded(work / name / n, run), sorted(worlds))))
                 for name, worlds in known.items()}
    for base, rows in planes.items():
        (results / f"{base}.json").write_text(json.dumps(rows, indent=0, sort_keys=True) + "\n")
    cells = [row for rows in planes.values() for row in rows.values()]
    lassos = [row["lasso"] for row in cells if "lasso" in row]
    exact = [(name, known[name][n], b) for name, rows in small.items() for n, b in rows.items()]
    zero = lambda b: b["proven"] and F(b["bound"]) == 0
    deep = bounded(work / "cases" / "deep", run)
    ran = json.loads((old / "score.json").read_text())
    twin = known["cases"]["plain-twin"]["lasso"]
    (work / "mislabelled.json").write_text(json.dumps(dict(twin, kind="exact")))
    args = ("check", work / "cases" / "graded" / "spec.json", work / "mislabelled.json", 1)
    mislabelled = ask(run, "sustain", *args)[0] is None and reference(*args)[0] is None
    # A certificate of zero borrowed by a world that goes on.
    dead = [work / b / n / "bound.json" for b, rows in planes.items() for n, r in rows.items() if verdict(r) == "UNSUSTAINABLE"]
    alive = [work / b / n / "spec.json" for b, rows in planes.items() for n, r in rows.items() if verdict(r) == "SUSTAINABLE"]
    lent = [ask(run, "sustain", "rate-check", spec, bound)[0] is None for i, spec in enumerate(alive) for bound in dead[i % 7::max(1, len(dead) // 8)]]
    drift = careless(work, run)
    rough, forgetful = (json.loads((results / f"rough-{n}.json").read_text()) for n in ("whole", "careless"))
    verify = json.loads((results / "verify-lean.json").read_text())
    bounds = cells + [b for _, _, b in exact] + [deep]
    tables = {base: plane(rows) for base, rows in planes.items()}
    counts = {base: dict(Counter(verdict(r) for r in rows.values())) for base, rows in planes.items()}
    lean = {n: (known["lean"][n]["verdict"], F(b["bound"]) == 0) for n, b in small["lean"].items()}
    checks = {
        "S1 every world of both planes has a bound that the other implementation proves": all(b["bound"] is not None and b["proven"] for b in bounds),
        "S2 every spoilt bound is refused": all(b["caught"] == b["spoilt"] for b in bounds),
        "S3 no bound of zero is accepted for a world that goes on": bool(lent) and all(lent),
        "S4 both implementations give every lasso the same proof over 3 laps": bool(lassos) and all(x["agreed"] for x in lassos),
        "S5 no world is both refuted and sustained": all(verdict(r) != "BOTH" for r in cells),
        "S6 no lasso exports faster than its bound": all(rate(r["lasso"]["proof"]) <= F(r["bound"]) for r in cells if "lasso" in r)
        and all(rate(f["proof"]) <= F(b["bound"]) for _, f, b in exact if f["proof"]),
        "S7 where every schedule was enumerated the bound never contradicts it": all(
            f["verdict"] != "SUSTAINABLE" and (f["most_units"] is None or f["most_units"] <= F(b["once"])) for _, f, b in exact if zero(b)),
        "S8 the reference agrees on every world of the small family": verify["verdict"] == "AGREE" and verify["worlds"] == len(known["lean"]),
        "S9 no real run breaks a constraint": not rough["worlds_that_break"] and not any(x["audit_broken"] for x in lassos),
        "S10 constraints that forget the last use are broken by real runs": bool(forgetful["worlds_that_break"]),
        "S11 a twin with more of every free stock stays alike, one with poor stocks does not": all(
            x["twins_alike"] and x["poor_twin_differs"] for x in lassos),
        "S12 a cycle that loses a fraction is refused by both, and does stop": len(drift) == 2 and all(d["refused_by_both"] and d["refusal"] for d in drift),
        "S13 an exact label on a cycle that leaves poorer ore is refused by both": mislabelled,
    }
    crit = {base: t["critical_life"] for base, t in tables.items()}
    column = lambda base, test: [c for o, c in crit[base].items() if test(o)]
    hypotheses = {
        "H1 in every column all refuted lives lie below all sustained ones": all(c["in_order"] for t in crit.values() for c in t.values()),
        "H2 plant: at 23 per cent of the fuel's heat or less no scanned life goes on": bool(column("plant", lambda o: o <= 23))
        and all(c["refuted_up_to"] == 90 for c in column("plant", lambda o: o <= 23)),
        "H3 plant: at 47 per cent or more some scanned life goes on": bool(column("plant", lambda o: o >= 47))
        and all(c["sustained_from"] is not None for c in column("plant", lambda o: o >= 47)),
        "H4 shop: at 35 per cent of good pieces or less no scanned life goes on": bool(column("shop", lambda o: o <= 35))
        and all(c["refuted_up_to"] == 90 for c in column("shop", lambda o: o <= 35)),
        "H5 shop: at 85 per cent or more some scanned life goes on": bool(column("shop", lambda o: o >= 85))
        and all(c["sustained_from"] is not None for c in column("shop", lambda o: o >= 85)),
        "H6 small family: energy is critical at the longest life": lean.get("l14-e1", ("",))[0] == "SUSTAINABLE" and lean.get("l14-e8", ("",))[0] == "UNSUSTAINABLE",
        "H7 small family: the bound is necessary and not sufficient": any(v == "UNSUSTAINABLE" and not z for v, z in lean.values())
        and any(v == "UNSUSTAINABLE" and z for v, z in lean.values()),
        "H8 the world the exact method left open is refuted": zero(deep),
    }
    lives = sorted({n[:3] for n in lean})
    print(json.dumps(dict(
        schema="poie.iccr3-round56-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks, hypotheses=hypotheses,
        planes=tables, verdicts=counts, worlds=len(cells), lassos=len(lassos),
        lasso_kinds=dict(Counter(x["proof"]["kind"] for x in lassos if x["proof"])),
        lap_ticks=[min(x["proof"]["lap_ticks"] for x in lassos), max(x["proof"]["lap_ticks"] for x in lassos)] if lassos else None,
        certificates=dict(proven=len(bounds), spoilt=sum(b["spoilt"] for b in bounds), borrowed=len(lent)),
        small=dict(shapes=verify["shapes"], by_energy={n: ("0" if z else "u") if v == "UNSUSTAINABLE" else v[0] for n, (v, z) in sorted(lean.items())},
                   verdicts=dict(Counter(f"{v}/{'zero' if z else 'positive'} bound" for v, z in lean.values())), lives=lives),
        round54=dict(Counter(f"{f['verdict']}/{'zero' if zero(b) else 'positive'} bound" for name, f, b in exact if name != "lean")),
        deep=dict(bound=deep["bound"], once=deep["once"], round54_run=ran["demonstrations"]["deep"]),
        rough=dict(whole=rough, careless=forgetful), drift=drift), indent=1))
    sys.exit(0 if all(checks.values()) else 1)


if __name__ == "__main__":
    main()
