#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 55 against audit/iccr3/round55/PREREG.md.

  score55.py ROUND54_RESULTS WORK_DIR KERNEL_BINARY

Every lasso of Round 54 is spoilt in every way listed in the registration and
given to both implementations. A spoilt lasso need not be invalid; what must
hold is that both sides agree, and that whatever both accept really closes.
"""
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import sustain_ref
from score54 import kernel, reference

LAPS = 20


def one(job):
    where, name, lasso, work, run = job
    spec_path = Path(work) / where / name / "spec.json"
    spec = json.loads(spec_path.read_text())
    scratch = Path(work) / f"{where}-{name}.json"
    cycle = lasso["cycle"]
    spoilt = [("drop", dict(lasso, cycle=cycle[:i] + cycle[i + 1:])) for i in range(len(cycle))]
    spoilt += [("idle", dict(lasso, cycle=["wait"] * len(cycle))), ("late", dict(lasso, prefix=lasso["prefix"] + ["wait"])),
               ("twice", dict(lasso, cycle=cycle + cycle))]
    rows, tight = [], len(cycle)
    for how, bad in spoilt:
        scratch.write_text(json.dumps(bad))
        mine, code = kernel(run, "check", spec_path, scratch, LAPS)
        theirs = reference(spec, bad, LAPS)
        accepted = (code == 0 and mine is not None, "refused" not in theirs)
        same_proof = accepted == (True, True) and mine == theirs
        rows.append((how, accepted, same_proof))
        if how == "drop" and accepted == (True, True):
            tight = min(tight, len(bad["cycle"]))
    return where, name, rows, sum(m == "wait" for m in cycle)


def main():
    results, work, run = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
    found = {where: json.loads((results / f"{where}.json").read_text()) for where in ("grid", "cases")}
    jobs = [(where, name, f["lasso"], work, run) for where, worlds in found.items() for name, f in sorted(worlds.items()) if f["lasso"]]
    with ProcessPoolExecutor(max_workers=6) as pool:
        done = list(pool.map(one, jobs))
    rows = [(where, name, *row) for where, name, rows, _ in done for row in rows]
    count = lambda test: sum(1 for r in rows if test(r))
    both, neither = (True, True), (False, False)
    by = lambda how: [r for r in rows if r[2] == how]
    shortenable = sorted(name for where, name, rs, _ in done if any(h == "drop" and a == both for h, a, _ in rs))
    # A lasso from a world of the other verdict, and a verdict altered.
    grid = found["grid"]
    dead = [n for n, f in sorted(grid.items()) if f["verdict"] == "UNSUSTAINABLE"]
    alive = [f for n, f in sorted(grid.items()) if f["verdict"] == "SUSTAINABLE"]
    spec_of = lambda name: json.loads((Path(work) / "grid" / name / "spec.json").read_text())
    borrowed = [("refused" in reference(spec_of(name), alive[i % len(alive)]["lasso"], 3)) for i, name in enumerate(dead)]
    forged_caught = 0
    for i, name in enumerate(dead[:8]):
        at = Path(work) / "forged" / name
        at.mkdir(parents=True)
        (at / "spec.json").write_text(json.dumps(spec_of(name)))
        fake = alive[i]
        (at / "analysis.json").write_text(json.dumps(dict(grid[name], verdict="SUSTAINABLE", lasso=fake["lasso"], proof=fake["proof"])))
        forged_caught += bool(sustain_ref.compare(at, grid[name]["k"])[3])
    checks = {
        "C1 84 lassos, every listed spoiling tried on both sides": len(done) == 84 and len(rows) == sum(len(j[2]["cycle"]) + 3 for j in jobs),
        "C2 the two implementations agree on every spoilt lasso": count(lambda r: r[3] in (both, neither)) == len(rows),
        "C3 whatever both accept closes for 20 laps with the same proof on both sides": all(r[4] for r in rows if r[3] == both),
        "C4 a cycle of waiting is always refused": all(r[3] == neither for r in by("idle")),
        "C5 a cycle run twice is always accepted": all(r[3] == both for r in by("twice")),
        "C6 for every lasso some deletion is refused": all(any(h == "drop" and a == neither for h, a, _ in rs) for _, _, rs, _ in done),
        "C7 a lasso borrowed by a refuted world is refused, 64 of 64": len(borrowed) == 64 and all(borrowed),
        "C8 a refuted world relabelled sustainable is caught, 8 of 8": forged_caught == 8,
    }
    print(json.dumps(dict(
        schema="poie.iccr3-round55-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks,
        spoilt=len(rows), refused_by_both=count(lambda r: r[3] == neither), accepted_by_both=count(lambda r: r[3] == both),
        disagreements=[list(r[:3]) for r in rows if r[3] not in (both, neither)][:10],
        deletions=dict(tried=len(by("drop")), still_a_lasso=sum(1 for r in by("drop") if r[3] == both)),
        late_start=dict(tried=len(by("late")), still_a_lasso=sum(1 for r in by("late") if r[3] == both)),
        lassos_with_a_superfluous_move=len(shortenable), which=shortenable), indent=1))


if __name__ == "__main__":
    main()
