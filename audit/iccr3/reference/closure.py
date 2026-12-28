#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Which coalitions of sites could keep going forever, at best?

The answer is a greatest fixed point: start from every (site, recipe) the
coalition is authorized for and keep striking out what lacks a lasting source
of some input, tool, energy or transport. Quantities, time and capacity are
ignored, so whatever survives is merely *not excluded*. What is struck out,
however, can run only finitely often in any execution whatsoever:

  By induction over the order of removal. Whatever an entry relies on came
  either from the finite initial stock or from entries removed earlier, which
  ran finitely often. Every machine serves finitely long, because it ages and
  each repair permanently lowers its maximum health.

Two boundary arguments exclude loops that would feed on themselves. Matter
that leaves with a service entered with the initial stock, which is finite, or
by extraction from a renewing reserve, so it must be traceable from there along
recipes. Energy enters with the initial stores, through generators, or held in
matter extracted from a renewing reserve (the kernel refuses any recipe that
yields more energy than it holds and draws).

So "not closed" is a proof about all plans, and "closed" is not a proof of
sustained operation: that needs an execution.

  closure.py DIR [SERVICE]       every DIR/<id>/spec.json; the service is `consume` unless named
  closure.py controls SPEC.json  the verdict after removing each recipe
"""
import json
import sys
from itertools import combinations
from pathlib import Path


def only(effect):
    return (effect, {}) if isinstance(effect, str) else next(iter(effect.items()))


def traceable(spec, alive):
    """Materials and machines that may contain extracted matter."""
    recipes, found = spec["recipes"], set()
    while True:
        before = len(found)
        for site, r in alive:
            rec, (effect, arg) = recipes[r], only(recipes[r]["effect"])
            sources = set(rec["inputs"]) | ({arg["kind"]} if effect == "scrap" else set())
            renewing = any(spec["sites"][site]["reserves"].get(m, {}).get("regen", 0) > 0 for m in rec["extracts"])
            if renewing or sources & found:
                found |= set(rec["outputs"]) | ({arg["kind"]} if effect == "build" else set())
        if len(found) == before:
            return found


def lasting(spec, coalition):
    """Surviving (site, recipe) pairs, or raise if the argument does not apply."""
    for name, kind in spec["kinds"].items():
        if kind["ageing"] < 1 or kind["fatigue"] < 1:
            raise ValueError(f"{name} may last forever")
    recipes, sites = spec["recipes"], spec["sites"]
    roads = {(l["from"], l["to"]) for l in spec["links"] if l["from"] in coalition and l["to"] in coalition}
    alive = {(s, r) for s in coalition for r in sites[s]["authorized"]}
    while True:
        # Kinds that can be renewed somewhere, and materials with a source.
        goods = {s: set() for s in coalition}
        fleet = {s: set() for s in coalition}
        for s, r in alive:
            effect, arg = only(recipes[r]["effect"])
            if not recipes[r]["exports"]:
                goods[s] |= set(recipes[r]["outputs"])
            if effect == "commission" and any(
                    only(recipes[q]["effect"]) == ("build", arg) for t, q in alive if t == s):
                fleet[s].add(arg["kind"])
        # Transport closure: a site ships only while it can renew its trucks.
        moved = True
        while moved:
            moved = False
            for a, b in roads:
                if not any(spec["kinds"][k].get("haul_g", 0) > 0 for k in fleet[a]):
                    continue
                for held in (goods, fleet):
                    if not held[a] <= held[b]:
                        held[b] |= held[a]
                        moved = True
        lit = {s for s in coalition if sites[s]["energy_inflow"] > 0
               and any(spec["kinds"][k].get("generates", 0) for k in fleet[s])}
        power = {s: s in lit or bool(lit) and any((s, r) in alive and recipes[r].get("releases", 0) for r in recipes)
                 for s in coalition}
        fresh = traceable(spec, alive)
        # Fuel: energy held in matter that is traceable to a renewing reserve
        # lasts as long as the recipe that releases it does.
        held = {m for m, x in spec["resources"].items() if x.get("energy", 0) > 0} & fresh
        for s, r in alive:
            if recipes[r].get("releases", 0) and held & set(recipes[r]["inputs"]):
                power[s] = True

        def supported(s, r):
            rec = recipes[r]
            effect, arg = only(rec["effect"])
            able = all(any(u["capability"] in spec["kinds"][k]["capabilities"] for k in fleet[s]) for u in rec["uses"])
            ore = all(sites[s]["reserves"].get(m, {}).get("regen", 0) > 0 for m, n in rec["extracts"].items() if n)
            # A freshly built machine is commissioned where it was built.
            target = {"commission": lambda: any((s, q) in alive and only(recipes[q]["effect"]) == ("build", arg)
                                                for q in recipes),
                      "repair": lambda: arg["kind"] in fleet[s],
                      "scrap": lambda: arg["kind"] in fleet[s]}.get(effect, lambda: True)()
            if rec["exports"] and not fresh & (set(rec["inputs"]) | set(rec["extracts"])):
                return False
            return able and ore and target and (power[s] or not rec["energy"]) and all(
                m in goods[s] for m, n in rec["inputs"].items() if n)

        kept = {x for x in alive if supported(*x)}
        if kept == alive:
            return alive
        alive = kept


def closed(spec, coalition, service="consume"):
    """Sites of the coalition whose service is not excluded in the long run."""
    return sorted(s for s, r in lasting(spec, coalition) if r == service)


def analyse(spec, service="consume"):
    sites = sorted(spec["sites"])
    minimal, counted = [], 0
    for size in range(1, len(sites) + 1):
        for group in combinations(sites, size):
            if any(set(m) <= set(group) for m in minimal):
                continue
            counted += 1
            if closed(spec, set(group), service):
                minimal.append(list(group))
    return dict(sites=len(sites), coalitions_refuted=counted - len(minimal), minimal_closed=minimal,
                served_jointly=len(closed(spec, set(sites), service)))


def controls(spec):
    """Take one recipe away from everybody; does the verdict follow?"""
    inessential = ("recycle", "remelt", "charge", "discharge", "repair-", "scrap-")
    out = {}
    for recipe in spec["recipes"]:
        less = json.loads(json.dumps(spec))
        for site in less["sites"].values():
            site["authorized"] = [r for r in site["authorized"] if r != recipe]
        kept = bool(closed(less, set(less["sites"])))
        out[recipe] = dict(closed=kept, essential=not recipe.startswith(inessential))
    return out


def main():
    if sys.argv[1] == "controls":
        print(json.dumps(controls(json.loads(Path(sys.argv[2]).read_text())), indent=1))
        return
    out = {}
    for path in sorted(Path(sys.argv[1]).glob("*/spec.json")):
        out[path.parent.name] = analyse(json.loads(path.read_text()), *sys.argv[2:3])
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
