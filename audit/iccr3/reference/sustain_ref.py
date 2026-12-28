#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent check of sustainability verdicts, on the reference executor.

Written against audit/iccr3/round54/DEFINITIONS.md; shares no code with
`crates/poie-evolution/src/sustain.rs`. It trusts nothing the kernel says:

* a lasso is replayed here and must return to its shape;
* a refutation is recomputed here: every shape reachable when stocks of K or
  more count as "any amount", every job tried on every machine, and no cycle
  among them may export.

  sustain_ref.py check SPEC.json LASSO.json LAPS [loose]
  sustain_ref.py endure SPEC.json LASSO.json MOST
  sustain_ref.py analyse DIR K        every DIR/<id>/{spec,analysis}.json
"""
import hashlib
import json
from collections import Counter
import pickle
import sys
from concurrent.futures import ProcessPoolExecutor
from itertools import permutations
from math import gcd
from pathlib import Path

from kernel_ref import canon
from limits_ref import Plant, Rejected, only

ANY = 1 << 40


def heaps(lots):
    out = {}
    for resource, pile in lots.items():
        merged = []
        for lot in pile:
            if merged and merged[-1][1] == lot["grade"]:
                merged[-1][0] += lot["qty"]
            else:
                merged.append([lot["qty"], lot["grade"]])
        out[resource] = [["w" if q >= ANY // 2 else q, g] for q, g in merged]
    return out


def shape(p):
    """What of a state can influence the future (DEFINITIONS.md, section 2)."""
    spec = p.spec
    period = spec["epoch"]
    for site in spec["sites"].values():
        for budget in site.get("budgets", {}).values():
            if budget["period"] > 0:
                period = period // gcd(period, budget["period"]) * budget["period"]
    place = {ident: n for n, ident in enumerate(sorted(p.assets))}
    sites = {}
    for name, s in p.sites.items():
        sites[name] = dict(
            energy=s["energy"], reserves=s["reserves"], lots=heaps(s["lots"]), yield_carry=s["yield_carry"],
            spent=s.get("spent", {}), conditions=[[c["what"], c["ppm"], c["until"] - p.now] for c in s["conditions"]])
    assets = [dict(kind=a["kind"], design=a["design"], site=a["site"], status=a["status"], health=a["health"],
                   max_health=a["max_health"], precision=a["precision"], mass_g=a["mass_g"])
              for _, a in sorted(p.assets.items())]
    jobs = [dict(site=j["site"], recipe=j["recipe"], design=j["design"], left=j["end"] - p.now,
                 tools=[place.get(t) for t in j["tools"]], target=place.get(j["target"]), mass_g=j["mass_g"],
                 added_g=j["added_g"], input_grade=j["input_grade"]) for _, j in sorted(p.jobs.items())]
    trips = [{"from": t["from"], "to": t["to"], "left": t["arrives"] - p.now, "vehicle": place.get(t["vehicle"]),
              "lots": heaps(t["lots"]), "assets": [place.get(a) for a in t["assets"]]}
             for _, t in sorted(p.trips.items())]
    orders = [dict(site=o["site"], recipe=o["recipe"], design=o["design"], tools=[place.get(t) for t in o["tools"]],
                   target=place.get(o["target"])) for _, o in sorted(p.orders.items())]
    return dict(phase=p.now % period, pending=len(spec["hidden"]["disturbances"]) - p.fired, sites=sites,
                assets=assets, jobs=jobs, shipments=trips, orders=orders, designs=p.designs)


def countable(spec):
    """Stocks that are only numbers (DEFINITIONS.md, section 3a).

    resource -> None if every consumer is blind to its grade, or the one grade
    every producer yields.
    """
    designed = {r for k in spec["kinds"].values() for a in k.get("axes", {}).values() for r in a["added_inputs"]}
    top = lambda r: r.get("max_grade", 1000)
    always, fixed = {}, {}
    while True:
        before = (len(always), len(fixed))
        for name, r in spec["recipes"].items():
            delta = r.get("grade_delta", 0)
            if delta >= top(r):
                always[name] = top(r)
            elif not any(u["sets_grade"] for u in r["uses"]):
                needed = [i for i, n in r["inputs"].items() if n > 0]
                if all(i in fixed for i in needed):
                    always[name] = max(0, min(min([fixed[i] for i in needed], default=1000) + delta, top(r)))
        for resource in spec["resources"]:
            makers = [n for n, r in spec["recipes"].items() if not r.get("exports") and r["outputs"].get(resource, 0) > 0]
            if makers and all(m in always for m in makers) and len({always[m] for m in makers}) == 1:
                fixed[resource] = always[makers[0]]
        if (len(always), len(fixed)) == before:
            break
    out = {}
    for resource in spec["resources"]:
        if resource in designed:
            continue
        users = [r for r in spec["recipes"].values() if r["inputs"].get(resource, 0) > 0]
        if all(r.get("min_grade", 0) <= 0 and r.get("grade_delta", 0) >= top(r) for r in users):
            out[resource] = None
        elif resource in fixed:
            out[resource] = fixed[resource]
    return out


def stocks_apart(form, numbers):
    """(the shape without the stocks that are numbers, those stocks)."""
    rest, stocks = json.loads(canon(form)), {}
    for name, site in rest["sites"].items():
        for resource, grade in numbers.items():
            piles = site["lots"].pop(resource, None)
            if piles is None:
                continue
            if grade is not None and any(g != grade for _, g in piles):
                raise Rejected(f"{resource} at {name} is not all of grade {grade}")
            stocks[f"{name}/{resource}"] = sum(ANY if q == "w" else q for q, _ in piles)
    return rest, stocks


def carries_apart(rest, spec, numbers):
    """Remove from `rest` and return the fractions of a piece carried over,
    where the product is a number or leaves the site (section 3b):
    (site, recipe, product) -> parts per million."""
    out = {}
    for name, site in rest["sites"].items():
        for key in list(site["yield_carry"]):
            recipe, _, product = key.rpartition("/")
            if spec["recipes"][recipe].get("exports") or product in numbers:
                out[name, recipe, product] = site["yield_carry"].pop(key)
    return out


def why_not_plain(spec):
    """None if every lot and machine keeps grade 1000 and stocks are numbers."""
    if len(spec["sites"]) != 1 or spec.get("links"):
        return "more than one site"
    if spec["hidden"]["disturbances"]:
        return "disturbances"
    for name, kind in spec["kinds"].items():
        if kind.get("axes") or kind["space"] < 1 or kind.get("provides"):
            return f"kind {name}"
    for name, recipe in spec["recipes"].items():
        effect, _ = only(recipe["effect"])
        if effect in ("research", "validate") or not recipe["uses"] or recipe.get("grade_delta", 0) != 0:
            return f"recipe {name}"
        if recipe.get("max_grade", 1000) < 1000 or recipe.get("occupies"):
            return f"recipe {name}"
    (site,) = spec["sites"].values()
    if site.get("budgets") or site.get("infrastructure"):
        return "budgets or infrastructure"
    if site["inventory_grade"] != 1000 or any(a["precision"] != 1000 for a in site["assets"]):
        return "grades"
    return None


def exported(p):
    return sum(n for s in p.sites.values() for n in s["exported"].values())


def play(p, move):
    """Apply one move of a schedule; returns the units it exported."""
    before, ids = exported(p), sorted(p.assets)
    if move == "wait":
        p.execute({"advance": {"to": p.now + 1}})
    else:
        body = move["start"]
        pick = lambda n: ids[n] if n is not None and 0 <= n < len(ids) else need_asset(n)
        target = None if body.get("target") is None else pick(body["target"])
        p.execute({"start": dict(site=body["site"], recipe=body["recipe"], tools=[pick(t) for t in body["tools"]],
                                 target=target)})
    return exported(p) - before


def need_asset(n):
    raise Rejected(f"no asset has rank {n}")


def check(spec, lasso, laps, strict=True):
    """Replay; return the proof summary or raise Rejected."""
    kind = lasso["kind"]
    if kind not in ("exact", "dominating", "drifting"):
        raise Rejected("unknown kind")
    everything = {r: None for r in spec["resources"]}
    if kind == "exact":
        numbers = {}  # every lot must come back
    elif not strict or (kind == "dominating" and why_not_plain(spec) is None):
        numbers = everything
    else:
        numbers = countable(spec)
    p = Plant(spec)
    for move in lasso["prefix"]:
        play(p, move)
    start, began = shape(p), p.now
    if start["pending"]:
        raise Rejected("disturbances are still to come")
    try:
        control, base = stocks_apart(start, numbers)
    except Rejected as why:
        raise Rejected(f"a dominating lasso proves nothing here: {why}")
    movable = countable(spec) if kind == "drifting" else {}
    owed = carries_apart(control, spec, movable) if kind == "drifting" else {}
    exports = lambda key: spec["recipes"][key[1]].get("exports")
    home = lambda key: "exported" if exports(key) else f"{key[0]}/{key[2]}"

    def mass(stocks, carry):
        """Whole pieces and fractions together."""
        total = Counter({k: n * 1_000_000 for k, n in stocks.items()})
        total["exported"] = exported(p) * 1_000_000
        for key, part in carry.items():
            total[home(key)] += part
        return total

    origin, first, fell = mass(base, owed), None, {}
    growth = units = ticks = None
    for n in range(1, max(laps, 1) + 1):
        try:
            got = sum(play(p, move) for move in lasso["cycle"])
        except (Rejected, KeyError) as why:
            raise Rejected(f"lap {n} refused: {why}")
        rest, stocks = stocks_apart(shape(p), numbers)
        carry = carries_apart(rest, spec, movable) if kind == "drifting" else {}
        if rest != control:
            raise Rejected(f"lap {n} does not return to its shape")
        gain = {k: stocks.get(k, 0) - base.get(k, 0) for k in sorted(set(base) | set(stocks))}
        gain = {k: g for k, g in gain.items() if g}
        if n == 1:
            growth, units, ticks = gain, got, p.now - began
            if units < 1:
                raise Rejected("the cycle exports nothing")
            if any(g < 0 for g in growth.values()) or (kind == "exact" and growth):
                raise Rejected(f"the cycle does not close: {growth}")
            for key, part in owed.items():
                if carry.get(key, 0) < part and not exports(key):
                    fell[home(key)] = fell.get(home(key), 0) + 1
            if strict and any(growth.get(k, 0) < n for k, n in fell.items()):
                raise Rejected(f"the cycle does not close: {fell} carried fractions fell, stocks change by {growth}")
            first = mass(stocks, carry)
        elif kind == "drifting":
            there = mass(stocks, carry)
            steady = all(there[k] - origin[k] == n * (first[k] - origin[k]) for k in {*origin, *first, *there})
            if not steady or (strict and any(g < 0 for g in gain.values())):
                raise Rejected(f"lap {n} breaks the drift lemma")
        elif got != units or gain != {k: g * n for k, g in growth.items()}:
            raise Rejected(f"lap {n} differs from lap 1")
    out = dict(kind=kind, units_per_lap=units, laps_replayed=max(laps, 1), lap_ticks=ticks, growth=growth)
    return out | ({"fell": fell} if fell else {})


def endure(spec, lasso, most):
    """Repeat the cycle until something is refused. A finite run: no proof."""
    p, units = Plant(spec), 0
    for move in lasso["prefix"]:
        units += play(p, move)
    for lap in range(most):
        for move in lasso["cycle"]:
            try:
                units += play(p, move)
            except (Rejected, KeyError) as why:
                return dict(laps=lap, units=units, ticks=p.now, refusal=str(why))
    return dict(laps=most, units=units, ticks=p.now, refusal=None)


# -- the graph of shapes ------------------------------------------------------
def copy_of(p):
    q = object.__new__(type(p))
    for key, value in vars(p).items():
        setattr(q, key, value if key in ("spec", "content") else pickle.loads(pickle.dumps(value, -1)))
    return q


def candidates(p):
    """Every start one could ask for, without judging whether it is allowed."""
    ranks = range(len(p.assets))
    for site, decl in sorted(p.spec["sites"].items()):
        for name in sorted(decl["authorized"]):
            recipe = p.spec["recipes"][name]
            effect, _ = only(recipe["effect"])
            if effect in ("research", "validate"):
                continue
            targets = [None] if effect in ("transform", "build") else list(ranks)
            for tools in permutations(ranks, len(recipe["uses"])):
                for target in targets:
                    yield {"start": dict(site=site, recipe=name, tools=list(tools), target=target)}


def saturate(p, k):
    found = False
    for site in p.sites.values():
        for resource, pile in site["lots"].items():
            if sum(lot["qty"] for lot in pile) >= k:
                site["lots"][resource] = [dict(pile[0], qty=ANY)]
                found = True
    return found


def explore(spec, k, limit=2_000_000):
    plain = why_not_plain(spec) is None
    first = Plant(spec)
    names, over, edges = {canon(shape(first)): 0}, [False], []
    queue, head = [(0, first)], 0
    while head < len(queue):
        at, p = queue[head]
        queue[head] = None
        head += 1
        if over[at] and not plain:
            continue
        for move in ["wait", *candidates(p)]:
            q = copy_of(p)
            try:
                units = play(q, move)
            except (Rejected, KeyError):
                continue
            flag = saturate(q, k)
            name = canon(shape(q))
            to = names.get(name)
            if to is None:
                if len(names) >= limit:
                    raise RuntimeError("too many shapes")
                to = names[name] = len(names)
                over.append(flag)
                queue.append((to, q))
            edges.append((at, to, units))
    return plain, names, over, edges


def components(n, edges, keep):
    """Kosaraju. Returns a component number per kept node, sources first."""
    fwd, back = [[] for _ in range(n)], [[] for _ in range(n)]
    for a, b, _ in edges:
        if keep[a] and keep[b]:
            fwd[a].append(b)
            back[b].append(a)
    seen, order = [False] * n, []
    for root in range(n):
        if not keep[root] or seen[root]:
            continue
        seen[root] = True
        stack = [(root, iter(fwd[root]))]
        while stack:
            node, rest = stack[-1]
            for nxt in rest:
                if not seen[nxt]:
                    seen[nxt] = True
                    stack.append((nxt, iter(fwd[nxt])))
                    break
            else:
                order.append(node)
                stack.pop()
    comp, count = [None] * n, 0
    for root in reversed(order):
        if comp[root] is not None:
            continue
        comp[root], stack = count, [root]
        while stack:
            for nxt in back[stack.pop()]:
                if comp[nxt] is None:
                    comp[nxt] = count
                    stack.append(nxt)
        count += 1
    return comp, count


def reachable(n, edges, keep):
    fwd = [[] for _ in range(n)]
    for a, b, _ in edges:
        if keep[a] and keep[b]:
            fwd[a].append(b)
    seen, stack = {0}, [0]
    while stack:
        for nxt in fwd[stack.pop()]:
            if nxt not in seen:
                seen.add(nxt)
                stack.append(nxt)
    return seen


def judge(spec, k):
    plain, names, over, edges = explore(spec, k)
    n = len(names)
    out = dict(plain=plain, k=k, states=n, edges=len(edges), saturated=sum(over),
               digest=hashlib.sha256("\n".join(sorted(names)).encode()).hexdigest())
    exact = [not flag for flag in over]
    comp, _ = components(n, edges, exact)
    within = reachable(n, edges, exact)
    if any(u and exact[a] and exact[b] and comp[a] == comp[b] and a in within for a, b, u in edges):
        return dict(out, verdict="SUSTAINABLE", by="exact")
    if not plain:
        return dict(out, verdict="UNDECIDED")
    comp, count = components(n, edges, [True] * n)
    if any(u and comp[a] == comp[b] for a, b, u in edges):
        return dict(out, verdict="OPEN")  # a cycle through "any amount": needs a lasso that replays
    best = [0] * count
    for a, b, u in sorted(edges, key=lambda e: -comp[e[0]]):
        best[comp[a]] = max(best[comp[a]], best[comp[b]] + u)
    return dict(out, verdict="UNSUSTAINABLE", most_units=best[comp[0]], attained=not any(over))


def compare(path, k):
    spec = json.loads((path / "spec.json").read_text())
    claim = json.loads((path / "analysis.json").read_text())
    mine, problems = judge(spec, k), []
    for key in ("plain", "k", "states", "edges", "saturated", "digest"):
        if mine[key] != claim[key]:
            problems.append(f"{key}: {mine[key]} here, {claim[key]} claimed")
    verdict = mine["verdict"]
    if claim["lasso"] is not None:
        try:
            proof = check(spec, claim["lasso"], 5)
            if {**proof, "laps_replayed": claim["proof"]["laps_replayed"]} != claim["proof"]:
                problems.append("proof summary differs")
        except Rejected as why:
            problems.append(f"lasso rejected: {why}")
            proof = None
        if verdict == "OPEN" and proof and proof["kind"] == "dominating":
            verdict = "SUSTAINABLE"
        if verdict == "SUSTAINABLE" and mine.get("by") == "exact" and claim["lasso"]["kind"] != "exact":
            problems.append("an exact lasso exists but a dominating one is claimed")
    elif verdict == "OPEN":
        verdict = "UNDECIDED"
    if verdict != claim["verdict"]:
        problems.append(f"verdict: {verdict} here, {claim['verdict']} claimed")
    if verdict == "UNSUSTAINABLE" and (mine["most_units"], mine["attained"]) != (claim["most_units"], claim["attained"]):
        problems.append(f"most units: {mine['most_units']} here, {claim['most_units']} claimed")
    return path.name, verdict, mine["states"], problems


def main():
    if sys.argv[1] == "check":
        spec, lasso = (json.loads(Path(a).read_text()) for a in sys.argv[2:4])
        try:
            print(json.dumps(check(spec, lasso, int(sys.argv[4]), strict=sys.argv[5:] != ["loose"]), indent=1))
        except Rejected as why:
            print(json.dumps({"refused": str(why)}))
            sys.exit(0 if sys.argv[5:] == ["loose"] else 1)
        return
    if sys.argv[1] == "endure":
        spec, lasso = (json.loads(Path(a).read_text()) for a in sys.argv[2:4])
        print(json.dumps(endure(spec, lasso, int(sys.argv[4])), indent=1))
        return
    root, k = Path(sys.argv[2]), int(sys.argv[3])
    paths = sorted(p.parent for p in root.glob("*/analysis.json"))
    with ProcessPoolExecutor(max_workers=6) as pool:
        results = list(pool.map(compare, paths, [k] * len(paths)))
    bad = {name: problems for name, _, _, problems in results if problems}
    summary = dict(verdict="AGREE" if results and not bad else "DIVERGE", worlds=len(results),
                   shapes=sum(n for _, _, n, _ in results), divergent=bad,
                   verdicts={v: sum(1 for _, x, _, _ in results if x == v) for v in sorted({r[1] for r in results})})
    print(json.dumps(summary, indent=1))
    sys.exit(0 if summary["verdict"] == "AGREE" else 1)


if __name__ == "__main__":
    main()
