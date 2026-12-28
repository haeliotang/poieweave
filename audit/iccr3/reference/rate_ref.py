#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""An upper bound on the long-run export rate of every schedule.

Over a long time no stock can be drawn below nothing, no reserve faster than
it seeps back, no machine used for more hours than it has or more wear than it
was built with. Averaged over time these are linear constraints on the rates
at which recipes complete (audit/iccr3/round56/DEFINITIONS.md, section 2). The
best export rate they allow bounds what any schedule achieves, and the
multipliers of the dual prove the bound: `poie-evolution sustain rate-check`
rebuilds the constraints from the specification and checks them, sharing no
code with this file.

  rate_ref.py SPEC.json            the bound and its certificate, as JSON
"""
import json
import sys
from fractions import Fraction as F
from pathlib import Path

PPM = 1_000_000


def only(effect):
    return (effect, {}) if isinstance(effect, str) else next(iter(effect.items()))


def constraints(spec):
    """rows: name -> ({variable: coefficient}, bound, once); objective.

    Every row reads sum(coefficient * variable) <= bound, variables >= 0, in
    rates; over the first T ticks the sums are at most bound * T + once.
    """
    if len(spec["sites"]) != 1:
        raise ValueError("the bound is for one site")
    (site, ) = spec["sites"].values()
    if spec["hidden"]["disturbances"]:
        raise ValueError("the bound is for calm worlds")
    if any(k.get("axes") for k in spec["kinds"].values()):
        raise ValueError("a world with design axes has no fixed lives or speeds")
    recipes = {n: spec["recipes"][n] for n in sorted(site["authorized"])}
    share = lambda r: F(r.get("yield_ppm", PPM), PPM)
    rows, objective = {}, {}

    def add(row, variable, coefficient, bound=0, once=0):
        terms, _, _ = rows.setdefault(row, ({}, F(bound), F(once)))
        if coefficient:
            terms[variable] = terms.get(variable, 0) + F(coefficient)

    present = {k: sum(a["kind"] == k for a in site["assets"]) for k in spec["kinds"]}
    owners, wears, restores = {}, {}, {}
    for kind, k in spec["kinds"].items():
        for capability in k["capabilities"]:
            owners.setdefault(capability, []).append(kind)
    for r in recipes.values():
        effect, arg = only(r["effect"])
        if effect == "repair":
            restores[arg["kind"]] = max(restores.get(arg["kind"], 0), arg["restore"])
        for use in r["uses"]:
            for kind in owners.get(use["capability"], []):
                wears[kind] = max(wears.get(kind, 0), use["wear"])

    def spell(kind):
        """Health a machine may use beyond what it has, each time it enters
        service: the last use may cost more than is left, and one ageing
        may fall outside."""
        ageing = spec["kinds"][kind]["ageing"]
        return max(wears.get(kind, 0), ageing, 1) - 1 + ageing

    def mending(kind):
        """How often a machine can be repaired, and what that can restore."""
        k, times, total = spec["kinds"][kind], 0, 0
        while k["fatigue"] > 0 and k["life"] - times * k["fatigue"] > k["fatigue"]:
            times += 1
            total += min(restores.get(kind, 0), k["life"] - times * k["fatigue"])
        return times, total

    health = lambda kind: present[kind] * (spec["kinds"][kind]["life"] + spell(kind))
    for name, r in recipes.items():
        x, (effect, arg) = f"x/{name}", only(r["effect"])
        for resource, n in r["inputs"].items():
            add(f"stock/{resource}", x, n, 0, site["inventory"].get(resource, 0))
        for resource, n in r["outputs"].items():
            if r.get("exports"):
                objective[x] = objective.get(x, 0) + n * share(r)
            else:
                add(f"stock/{resource}", x, -n * share(r), 0, site["inventory"].get(resource, 0))
        for resource, n in r["extracts"].items():
            held = site["reserves"].get(resource, {})
            add(f"reserve/{resource}", x, n, held.get("regen", 0), held.get("amount", 0))
        add("energy", x, r["energy"] - r.get("releases", 0) * share(r), 0, site["energy"])
        for use in r["uses"]:
            add(f"time/{use['capability']}", x, r["duration"])
            makers = owners.get(use["capability"], [])
            if len(makers) == 1:
                add(f"health/{makers[0]}", x, use["wear"], 0, health(makers[0]))
        kind = arg.get("kind")
        k = spec["kinds"].get(kind)
        if effect == "commission":
            add(f"built/{kind}", x, 1)
        elif effect == "build":
            times, total = mending(kind)
            add(f"built/{kind}", x, -share(r))
            add(f"scrapped/{kind}", x, -share(r), 0, present[kind])
            add(f"health/{kind}", x, -(k["life"] + spell(kind)) * share(r), 0, health(kind))
            if k["fatigue"] > 0:
                add(f"repairs/{kind}", x, -times * share(r), 0, times * present[kind])
                add(f"mendable/{kind}", x, -total * share(r), 0, total * present[kind])
        elif effect == "scrap":
            add(f"scrapped/{kind}", x, 1, 0, present[kind])
        elif effect == "repair":
            times, total = mending(kind)
            add(f"health/{kind}", x, -spell(kind), 0, health(kind))
            add(f"health/{kind}", f"m/{kind}", 0 if f"m/{kind}" in rows[f"health/{kind}"][0] else -1)
            add(f"mended/{kind}", x, -min(arg["restore"], k["life"] - k["fatigue"]))
            rows[f"mended/{kind}"][0][f"m/{kind}"] = F(1)
            if k["fatigue"] > 0:
                add(f"repairs/{kind}", x, 1, 0, times * present[kind])
                add(f"mendable/{kind}", x, 0, 0, total * present[kind])
                rows[f"mendable/{kind}"][0][f"m/{kind}"] = F(1)
    add("energy", "g", -1, 0, site["energy"])
    add("sun", "g", 1, site["energy_inflow"])
    add("generators", "g", 1)
    for kind, k in spec["kinds"].items():
        a = f"a/{kind}"
        add("generators", a, -k.get("generates", 0))
        add("space", a, k["space"], max(site["space"], sum(n * spec["kinds"][x]["space"] for x, n in present.items())))
        add(f"health/{kind}", a, F(k["ageing"], spec["epoch"]), 0, health(kind))
        for capability in k["capabilities"]:
            add(f"time/{capability}", a, -k["slots"])
    return rows, objective


def solve(rows, objective):
    """Simplex with Bland's rule over the rationals. Returns (optimum or None
    if unbounded, primal, dual)."""
    names = sorted(rows)
    variables = sorted({v for terms, _, _ in rows.values() for v in terms} | set(objective))
    n, m = len(variables), len(names)
    table = [[rows[r][0].get(v, F(0)) for v in variables] + [F(int(i == j)) for j in range(m)] + [rows[r][1]]
             for i, r in enumerate(names)]
    cost = [-F(objective.get(v, 0)) for v in variables] + [F(0)] * (m + 1)
    basis = list(range(n, n + m))
    while True:
        enter = next((j for j in range(n + m) if cost[j] < 0), None)
        if enter is None:
            break
        ratios = [(table[i][-1] / table[i][enter], basis[i], i) for i in range(m) if table[i][enter] > 0]
        if not ratios:
            return None, {}, {}
        _, _, leave = min(ratios)
        pivot = table[leave][enter]
        table[leave] = [v / pivot for v in table[leave]]
        for i in range(m):
            if i != leave and table[i][enter]:
                factor = table[i][enter]
                table[i] = [a - factor * b for a, b in zip(table[i], table[leave])]
        factor = cost[enter]
        cost = [a - factor * b for a, b in zip(cost, table[leave])]
        basis[leave] = enter
    primal = {variables[b]: table[i][-1] for i, b in enumerate(basis) if b < n and table[i][-1]}
    dual = {names[j]: cost[n + j] for j in range(m) if cost[n + j]}
    return cost[-1], primal, dual


def bound(spec):
    rows, objective = constraints(spec)
    best, primal, dual = solve(rows, objective)
    text = lambda table: {k: str(v) for k, v in sorted(table.items())}
    if best is None:
        return dict(schema="poie.iccr3-rate-bound/2", bound=None, once=None, dual={}, rates={})
    assert best == sum(y * rows[r][1] for r, y in dual.items()), "dual value"
    return dict(schema="poie.iccr3-rate-bound/2", bound=str(best),
                once=str(sum(y * rows[r][2] for r, y in dual.items())), dual=text(dual), rates=text(primal))


if __name__ == "__main__":
    print(json.dumps(bound(json.loads(Path(sys.argv[1]).read_text())), indent=1))
