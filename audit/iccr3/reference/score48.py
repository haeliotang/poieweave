#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 48 against audit/iccr3/round48/PREREG.md: score48.py RESULTS_DIR"""
import json
import sys
from pathlib import Path

from score47 import interval, rate, sign_test

# file -> organisations, sites, endowment, shocks, seeds
PLAN = {
    "two": (["autarky", "open", "specialist", "isolated"], 2, "uneven", ["none"], 32),
    "four": (["autarky", "open", "specialist", "isolated"], 4, "uneven", ["none"], 32),
    "four-even": (["autarky", "open", "specialist"], 4, "even", ["none"], 32),
    "eight": (["open", "specialist", "concentrated"], 8, "uneven", ["none", "hub", "other", "roads"], 32),
    "eight-autarky": (["autarky"], 8, "uneven", ["none", "hub"], 32),
    "sixteen": (["autarky", "open", "specialist"], 16, "uneven", ["none"], 8),
    "thirty-two": (["autarky", "open", "specialist"], 32, "uneven", ["none"], 8),
}


def division(run):
    """How far sites differ in what they do: 0 when every site has the same mix
    of stages, near 1 when each does one stage of many. Mean
    Krugman distance to the federation's mix, weighted by a site's batches."""
    total = [sum(site[k] for site in run["stages_by_site"]) for k in range(4)]
    everything = sum(total)
    distance = 0
    for site in run["stages_by_site"]:
        if sum(site):
            distance += sum(abs(site[k] * everything - total[k] * sum(site)) for k in range(4)) / 2
    return distance / everything**2


def later(run, skip, tenths):
    """Goods consumed after the shock at every site but `skip`."""
    return sum(n for t in run["site_goods_by_tenth"][5:tenths] for i, n in enumerate(t) if i != skip)


def loss(hit, twin, tenths=10, everyone=False):
    skip = None if everyone else int(hit["struck"][1:])
    return round(1 - later(hit, skip, tenths) / max(1, later(twin, skip, tenths)), 4)


def paired(a, b):
    """Is a larger than b, seed by seed?"""
    wins, losses = sum(x > y for x, y in zip(a, b)), sum(x < y for x, y in zip(a, b))
    return dict(wins=wins, losses=losses, p=sign_test(wins, losses), difference=interval([x - y for x, y in zip(a, b)]))


def summary(rows):
    n = rows[0]["sites"]
    mean = lambda f: interval([f(r) for r in rows])
    return dict(
        goods_per_site=mean(lambda r: r["goods"] / n), last_tenth_per_site=mean(lambda r: r["goods_by_tenth"][9] / n),
        energy_per_good=mean(lambda r: r["energy_used"] / max(1, r["goods"])),
        ore_per_good=mean(lambda r: r["ore_drawn"] / max(1, r["goods"])),
        haulage_share_of_energy=mean(lambda r: r["haulage_energy"] / r["energy_used"]),
        machines_built_per_1000_goods=mean(lambda r: 1000 * r["machines_built"] / max(1, r["goods"])),
        division_of_labour=mean(division), shipments=mean(lambda r: r["shipments"]), swaps=mean(lambda r: r["swaps"]),
        machines_shipped=mean(lambda r: r["machines_shipped"]), cells_shipped=mean(lambda r: r["cells_shipped"]),
        supplier_switches=mean(lambda r: r["supplier_switches"]), foreign_machines=mean(lambda r: r["foreign_machines"]),
        idle_site_share=mean(lambda r: r["idle_sites"] / n), min_generation=mean(lambda r: r["min_generation"]),
        all_sites_served_to_the_end=rate(sum(r["idle_sites"] == 0 for r in rows), len(rows)))


def score(out, PLAN, generation=2):
    """Everything Round 48 computes, for any plan with the same campaigns."""
    read = lambda name: json.loads((out / f"{name}.json").read_text())
    data = {name: read(name) for name in PLAN}
    checked, closure, controls = read("verify"), read("closure"), read("closure-controls")
    table, complete = {}, True
    for name, (organisations, sites, endowment, shocks, seeds) in PLAN.items():
        want = {(o, x, s) for o in organisations for x in shocks for s in range(1, seeds + 1)}
        got = {(r["organisation"], r["shock"], r["seed"]) for r in data[name]}
        shape = all(r["sites"] == sites and r["endowment"] == endowment for r in data[name])
        complete &= want == got and shape and len(data[name]) == len(want)
        table[name] = {(r["organisation"], r["shock"], r["seed"]): r for r in data[name]}
    runs = sum(map(len, data.values()))

    def series(name, organisation, shock="none"):
        return [table[name][organisation, shock, s] for s in range(1, PLAN[name][4] + 1)]

    goods = lambda rows: [r["goods"] for r in rows]
    eight = lambda o, x, tenths=10, everyone=False: [
        loss(hit, twin, tenths, everyone) for hit, twin in zip(series("eight", o, x), series("eight", o))]
    gain = lambda name: [o / a for o, a in zip(goods(series(name, "open")), goods(series(name, "autarky")))]

    joint, alone = series("four", "specialist"), series("four", "isolated")
    renewed = [r["seed"] for r in joint if r["idle_sites"] == 0 and r["min_generation"] >= generation]
    # Round 48 keeps its wording byte for byte; other thresholds are named as they are.
    times = {1: "once", 2: "twice"}.get(generation, f"{generation} times")
    small = [v for k, v in closure.items() if k.startswith(("specialist-2-", "specialist-4-"))]
    lonely = [v for k, v in closure.items() if k.startswith("isolated-")]
    checks = {
        "F1 every registered run reported": complete,
        "F2 reference re-executes every run": checked["checked"] == runs and not checked["divergent"],
        "F3 proof: no proper part of 2 or 4 specialists is closed, together they are not excluded":
            len(small) == 64 and all(v["served_jointly"] == v["sites"] and len(v["minimal_closed"]) == 1
                                     and len(v["minimal_closed"][0]) == v["sites"] for v in small)
            and len(lonely) == 64 and all(not v["minimal_closed"] for v in lonely),
        "F4 the closure proof reacts to every removed essential recipe and to no inessential one":
            all(v["closed"] != v["essential"] for v in controls.values()) and len(controls) > 20,
        f"F5 execution: cut off, every specialist stops; joined, whole federations renew every machine {times}":
            all(r["idle_sites"] == r["sites"] for r in series("two", "isolated") + alone) and len(renewed) >= 16,
        "F6 goods, machines and energy change hands, some in atomic swaps": all(
            sum(r[k] for r in joint) > 0 for k in ("shipments", "machines_shipped", "cells_shipped", "swaps", "foreign_machines")),
    }
    tests = {
        "H1 trade among generalists raises output when endowments differ (8 sites)":
            paired(goods(series("eight", "open")), goods(series("eight-autarky", "autarky"))),
        "H2 trade gains more under uneven than under even endowments (4 sites)": paired(gain("four"), gain("four-even")),
        "H3 local constraints alone make identical sites divide labour (4 sites, open: uneven > even)":
            paired([division(r) for r in series("four", "open")], [division(r) for r in series("four-even", "open")]),
        "H4 other sites lose more to the loss of a machine builder when specialised than when merely trading":
            paired(eight("specialist", "hub"), eight("open", "hub")),
        "H5 cascade: losing the only builder hurts the others more than losing another site (concentrated)":
            paired(eight("concentrated", "hub"), eight("concentrated", "other")),
        "H6 a second builder protects: concentrated loses more than specialist":
            paired(eight("concentrated", "hub"), eight("specialist", "hub")),
        "H7 cut roads cost the specialists more than the traders while they last":
            paired(eight("specialist", "roads", 6, True), eight("open", "roads", 6, True)),
        "H8 one-stage specialists out-produce autarky (8 sites); predicted to FAIL":
            paired(goods(series("eight", "specialist")), goods(series("eight-autarky", "autarky"))),
    }
    struck = lambda rows: [r["site_goods_by_tenth"][9][int(r["struck"][1:])] for r in rows]
    recovery = {o: rate(sum(n > 0 for n in struck(series(name, o, "hub"))), PLAN["eight"][4])
                for name, o in [("eight", "open"), ("eight", "specialist"), ("eight", "concentrated"), ("eight-autarky", "autarky")]}
    result = dict(
        schema="poie.iccr3-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks,
        hypotheses={k: dict(supported=v["p"] < 0.05, **v) for k, v in tests.items()},
        losses_after_shock={f"{o}/{x}": dict(others=interval(eight(o, x)), everyone=interval(eight(o, x, 10, True)),
                                             others_lose_half=rate(sum(v > 0.5 for v in eight(o, x)), PLAN["eight"][4]))
                            for o in PLAN["eight"][0] for x in ("hub", "other", "roads")},
        struck_builder_site_lives_again=recovery, **{f"federations_renewed_{times.replace(' ', '_')}": len(renewed)},
        scale={f"{name}/{o}": summary(series(name, o)) for name, plan in PLAN.items() for o in plan[0]})
    return result


if __name__ == "__main__":
    print(json.dumps(score(Path(sys.argv[1]), PLAN), indent=1))
