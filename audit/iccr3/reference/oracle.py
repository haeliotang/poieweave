#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Decide production goals independently of the planner.

  oracle.py PROBLEMS.jsonl > LABELS.jsonl

It shares no code or algorithm with `discover.rs`: it searches forwards over
exact stock levels with A*, bounded by the dual of a linear program, and it may
read everything the planner may not (true design gains). Per goal it reports

  SOLVABLE    a witness schedule, executed by the reference executor
  INFEASIBLE  a proof under relaxations that only make things easier
  UNKNOWN     neither, within the node limit

plus a lower bound on the energy of any solution, the exact least energy (ignoring
time) with the machines at hand, and whether the documented
library alone provably cannot reach the goal (`novel`).
"""
import heapq
import itertools
import json
import sys
from concurrent.futures import ProcessPoolExecutor

from kernel_ref import Plant, Rejected, only

LIMIT = 60_000


def dual(actions, need):
    """Prices y >= 0 with y.delta <= cost for every action, maximising y.need.

    Dense simplex on the (feasible at y = 0) dual; the result is rescaled so
    that rounding can never make a price too high.
    """
    keys = sorted({k for a in actions for k in a["delta"]} | set(need))
    rows = [[float(a["delta"].get(k, 0)) for k in keys] for a in actions]
    m, n = len(rows), len(keys)
    table = [row + [float(i == j) for j in range(m)] + [float(actions[i]["cost"])] for i, row in enumerate(rows)]
    goal = [-float(need.get(k, 0)) for k in keys] + [0.0] * (m + 1)
    basis = [n + i for i in range(m)]
    for _ in range(500):
        enter = next((j for j in range(n + m) if goal[j] < -1e-9), None)
        if enter is None:
            break
        ratios = [(table[i][-1] / table[i][enter], basis[i], i) for i in range(m) if table[i][enter] > 1e-9]
        if not ratios:
            return None  # unbounded prices: the need cannot be met at any cost
        _, _, out = min(ratios)
        pivot = table[out][enter]
        table[out] = [v / pivot for v in table[out]]
        for row in table[:out] + table[out + 1:] + [goal]:
            factor = row[enter]
            if factor:
                row[:] = [v - factor * w for v, w in zip(row, table[out])]
        basis[out] = enter
    prices = dict.fromkeys(keys, 0.0)
    for i, b in enumerate(basis):
        if b < n:
            prices[keys[b]] = max(0.0, table[i][-1])
    worst = 1.0
    for a in actions:
        value = sum(prices[k] * d for k, d in a["delta"].items())
        if value > a["cost"]:
            worst = max(worst, value / a["cost"] if a["cost"] else float("inf"))
    return {k: v / worst * (1 - 1e-9) for k, v in prices.items() if v}


def search(start, actions, need, limit=LIMIT, keep=1):
    """A* over stock levels. Yields up to `keep` goal paths, cheapest first;
    the second result is True when the space was exhausted or answered."""
    prices = dual(actions, {k: n - start.get(k, 0) for k, n in need.items()} | {k: -v for k, v in start.items() if k not in need})
    if prices is None:
        return [], True
    keys = sorted(set(start) | {k for a in actions for k in a["delta"]} | set(need))
    index = {k: i for i, k in enumerate(keys)}
    moves = [(a, [(index[k], n) for k, n in a["pre"].items()], [(index[k], n) for k, n in a["delta"].items() if n]) for a in actions]
    wanted = [(index[k], n) for k, n in need.items()]
    price = [prices.get(k, 0.0) for k in keys]
    target = sum(prices.get(k, 0.0) * n for k, n in need.items())
    estimate = lambda s: max(0.0, target - sum(p * q for p, q in zip(price, s) if p))
    first = tuple(start.get(k, 0) for k in keys)
    # Ties go to the deepest state: most orders of independent steps cost the same.
    heap, came, cost = [(0.0, 0, 0, first)], {first: None}, {first: 0}
    found, tick, done = [], itertools.count(1), set()
    while heap:
        _, spent, _, state = heapq.heappop(heap)
        spent = -spent
        if state in done:
            continue
        done.add(state)
        if all(state[i] >= n for i, n in wanted):
            path, at = [], state
            while came[at]:
                at, step = came[at]
                path.append(step)
            found.append((spent, path[::-1]))
            if len(found) == keep:
                return found, True
            continue
        if len(done) > limit:
            return found, False
        for action, pre, delta in moves:
            if all(state[i] >= n for i, n in pre):
                after = list(state)
                for i, n in delta:
                    after[i] += n
                after, total = tuple(after), spent + action["cost"]
                if total < cost.get(after, float("inf")):
                    cost[after], came[after] = total, (state, action)
                    heapq.heappush(heap, (round(total + estimate(after), 6), -total, next(tick), after))
    return found, True


class Model:
    """Untimed view of a problem for a given set of machines."""

    def __init__(self, problem, allowed=None):
        self.spec, self.goal = problem["spec"], problem["goal"]
        self.links = [] if allowed is not None else self.spec["links"]
        self.authorized = {
            s: [r for r in v["authorized"] if allowed is None or r in allowed] for s, v in self.spec["sites"].items()}
        self.plant = Plant(self.spec)
        self.seed = [(a["site"], a["kind"], ()) for a in self.plant.assets.values()]
        self.start = {}
        for s, v in self.spec["sites"].items():
            for r, n in v["inventory"].items():
                self.start[s, r] = n
            for r, x in v["reserves"].items():
                self.start[s, "~" + r] = x["amount"] + x["regen"] * self.goal["deadline"]
        self.need = {(self.goal["site"], self.goal["resource"]): self.goal["qty"]}

    def performance(self, kind, levels):
        self.plant.designs["probe"] = dict(kind=kind, levels=dict(levels))
        out = self.plant.rating(kind, "probe")
        del self.plant.designs["probe"]
        return out

    def recipe(self, site, verb, kind):
        for r in self.authorized[site]:
            if self.spec["recipes"][r]["effect"] == {verb: {"kind": kind}}:
                return r
        return None

    def designs(self, kind):
        axes = self.spec["kinds"][kind]["axes"]
        choices = [[(a, n) for n in range(axes[a]["max_level"] + 1)] for a in sorted(axes)]
        return [tuple((a, n) for a, n in pick if n) for pick in itertools.product(*choices)]

    def equipment(self):
        """Every machine that some site is authorized to add."""
        out = []
        for site in self.authorized:
            for kind in self.spec["kinds"]:
                if self.recipe(site, "build", kind) and self.recipe(site, "commission", kind):
                    for levels in self.designs(kind):
                        if not levels or self.recipe(site, "research", kind) and self.recipe(site, "validate", kind):
                            out.append((site, kind, levels))
        return out

    def stages(self, machine):
        site, kind, levels = machine
        return [self.recipe(site, v, kind) for v in (("research", "build", "validate", "commission") if levels else ("build", "commission"))]

    def bill(self, machine):
        site, kind, levels = machine
        bill = {}
        for r in self.stages(machine):
            for i, n in self.spec["recipes"][r]["inputs"].items():
                bill[site, i] = bill.get((site, i), 0) + n
        for axis, level in levels:
            for i, n in self.spec["kinds"][kind]["axes"][axis]["added_inputs"].items():
                bill[site, i] = bill.get((site, i), 0) + n * level
        return bill

    def offers(self, machines):
        out = {}
        for site, kind, levels in machines:
            p = self.performance(kind, levels)
            for c in self.spec["kinds"][kind]["capabilities"]:
                best = out.setdefault((site, c), [10**9, 0])
                best[0], best[1] = min(best[0], p["energy_pct"]), max(best[1], p["speed_pct"])
        return out

    def runnable(self, site, r, offers):
        """(energy, duration) with the best machines, or None."""
        rec, best = self.spec["recipes"][r], [offers.get((site, u["capability"])) for u in self.spec["recipes"][r]["uses"]]
        if None in best:
            return None
        energy = rec["energy"] * max((b[0] for b in best), default=100) // 100
        return energy, -(-rec["duration"] * 100 // min((b[1] for b in best), default=100))

    def actions(self, machines):
        offers, out = self.offers(machines), []
        for site, names in self.authorized.items():
            for name in names:
                rec = self.spec["recipes"][name]
                able = rec["effect"] == "transform" and not rec["exports"] and self.runnable(site, name, offers)
                if not able:
                    continue
                pre = {(site, i): n for i, n in rec["inputs"].items()} | {(site, "~" + i): n for i, n in rec["extracts"].items()}
                delta = {k: -n for k, n in pre.items()}
                for o, n in rec["outputs"].items():
                    delta[site, o] = delta.get((site, o), 0) + n
                out.append(dict(run=(site, name), pre=pre, delta=delta, cost=able[0], time=able[1]))
        for link in self.links:
            vehicles = [k for s, k, _ in machines if s == link["from"]]
            haul = max((self.spec["kinds"][k]["haul_g"] for k in vehicles), default=0)
            for r, x in self.spec["resources"].items():
                if haul >= x["mass_g"]:
                    a, b = (link["from"], r), (link["to"], r)
                    kilos = -(-x["mass_g"] // 1000)
                    out.append(dict(haul=(link["from"], link["to"], r), pre={a: 1}, delta={a: -1, b: 1},
                                    cost=kilos * link["energy_per_kg"], time=link["delay"]))
        return out

    def ideal(self):
        """Everything that could ever be built, already there and free."""
        machines, options = list(self.seed), self.equipment()
        while True:
            offers = self.offers(machines)
            more = [m for m in options if m not in machines and all(self.runnable(m[0], r, offers) for r in self.stages(m))]
            if not more:
                return machines
            machines += more

    def earliest(self, actions):
        """Lower bound on the time at which the goal can first be in stock."""
        ready = {k: 0 for k, n in self.start.items() if n > 0}
        changed = True
        while changed:
            changed = False
            for a in actions:
                if all(k in ready for k in a["pre"]):
                    end = max((ready[k] for k, n in a["pre"].items() if self.start.get(k, 0) < n), default=0) + a["time"]
                    for k, n in a["delta"].items():
                        if n > 0 and end < ready.get(k, 10**9):
                            ready[k], changed = end, True
        (k, n), = self.need.items()
        if self.start.get(k, 0) >= n:
            return 0
        fresh = [max((ready[i] for i, q in a["pre"].items() if self.start.get(i, 0) < q), default=0) + a["time"]
                 for a in actions if a["delta"].get(k, 0) > 0 and all(i in ready for i in a["pre"])]
        return min(fresh, default=10**9)

    def impossible(self):
        """Reason why no plan exists, else None; an energy lower bound for any
        plan; and the exact optimum for plans that add no machine."""
        actions = self.actions(self.ideal())
        budget = sum(s["energy"] + s["energy_inflow"] * self.goal["deadline"] for s in self.spec["sites"].values())
        paths, complete = search(self.start, actions, self.need)
        if complete and not paths:
            return "no route", None, None
        if self.earliest(actions) > self.goal["deadline"]:
            return "too slow", None, None
        if not paths:
            return None, None, None
        if paths[0][0] > budget:
            return "too little energy", None, None
        # Any plan either adds no machine or also pays for adding one.
        offers = self.offers(self.ideal())
        added = [sum(self.runnable(m[0], r, offers)[0] for r in self.stages(m)) for m in self.equipment()
                 if all(self.runnable(m[0], r, offers) for r in self.stages(m))]
        with_new = paths[0][0] + min(added, default=10**9)
        as_is, complete = search(self.start, self.actions(self.seed), self.need)
        least = with_new if not complete else min(with_new, as_is[0][0] if as_is else with_new)
        exact = as_is[0][0] if as_is else None
        return (None, least, exact) if least <= budget else ("too little energy", None, None)


def schedule(model, path, machine, patient):
    """List-schedule a path on the reference executor; commands or None."""
    plant, goal = Plant(model.spec), model.goal
    todo = [dict(kind="equip", stages=model.stages(machine), asset=None, job=None)] if machine else []
    todo += [dict(kind="act", action=a) for a in path]
    done = []

    def attempt(command):
        try:
            events = plant.execute(command)
        except (Rejected, KeyError):
            return None
        done.append(command)
        return events

    def tools(site, recipe):
        chosen = []
        for use in model.spec["recipes"][recipe]["uses"]:
            fit = [(plant.rating(a["kind"], a["design"]), i) for i, a in plant.assets.items()
                   if a["site"] == site and a["status"] == "available" and i not in chosen and not plant.holders(i)
                   and use["capability"] in model.spec["kinds"][a["kind"]]["capabilities"]]
            if not fit:
                return None
            chosen.append(min(fit, key=lambda f: (f[0]["energy_pct"] / f[0]["speed_pct"], f[1]))[1])
        return chosen

    while True:
        stock = sum(x["qty"] for x in plant.sites[goal["site"]]["lots"].get(goal["resource"], []))
        if stock >= goal["qty"]:
            return done
        moved = False
        for t in list(todo):
            if t["kind"] == "equip":
                site, kind, levels = machine
                if t["job"] in plant.jobs:
                    continue
                if t["job"] and t["asset"] is None:
                    t["asset"] = next((i for i, a in plant.assets.items() if a["made_by"] == t["job"]), None)
                if not t["stages"]:
                    todo.remove(t)
                    continue
                recipe = t["stages"][0]
                chosen, effect = tools(site, recipe), only(model.spec["recipes"][recipe]["effect"])[0]
                if chosen is None:
                    continue
                name = "design" if levels else None
                if effect == "research":
                    events = attempt({"research": dict(site=site, recipe=recipe, tools=chosen, design=name, levels=dict(levels), parent=None)})
                else:
                    target = t["asset"] if effect in ("validate", "commission") else None
                    events = attempt({"start": dict(site=site, recipe=recipe, tools=chosen, target=target,
                                                    design=name if effect == "build" else None)})
                if events:
                    t["job"], moved = events[0]["job_started"]["job"], True
                    t["stages"] = t["stages"][1:]
                continue
            action = t["action"]
            if "haul" in action:
                a, b, r = action["haul"]
                same = [x for x in todo if x["kind"] == "act" and x["action"].get("haul") == (a, b, r)]
                vehicle = next((i for i, v in plant.assets.items() if v["site"] == a and v["status"] == "available"
                                and model.spec["kinds"][v["kind"]]["haul_g"] > 0 and not plant.holders(i)), None)
                if vehicle is None or t not in same:
                    continue
                fits = model.spec["kinds"][plant.assets[vehicle]["kind"]]["haul_g"] // model.spec["resources"][r]["mass_g"]
                for load in range(min(len(same), fits), 0, -1):
                    leg = {"from": a, "to": b, "vehicle": vehicle, "resources": {r: load}, "assets": []}
                    if attempt({"ship": {"legs": [leg]}}):
                        gone = {id(x) for x in same[:load]}
                        todo[:] = [x for x in todo if id(x) not in gone]
                        moved = True
                        break
                continue
            site, recipe = action["run"]
            building = any(x["kind"] == "equip" for x in todo)
            if patient and building and any(u["capability"] in model.spec["kinds"][machine[1]]["capabilities"]
                                            for u in model.spec["recipes"][recipe]["uses"]) and (plant.jobs or patient > 1):
                continue
            chosen = tools(site, recipe)
            if chosen is not None and attempt({"start": dict(site=site, recipe=recipe, tools=chosen, target=None, design=None)}):
                todo.remove(t)
                moved = True
        ends = [j["end"] for j in plant.jobs.values()] + [x["arrives"] for x in plant.trips.values()]
        if not ends and not moved and all(s["energy"] >= model.spec["sites"][n]["energy_store"] or not model.spec["sites"][n]["energy_inflow"]
                                          for n, s in plant.sites.items()):
            return None
        to = min(ends, default=plant.now + 1)
        if to > goal["deadline"]:
            return None
        attempt({"advance": {"to": to}})


def decide(line):
    problem = json.loads(line)
    model = Model(problem)
    why, least, exact = model.impossible()
    library = Model(problem, set(problem["library"]))
    out = dict(id=problem["id"], label="UNKNOWN", why=why, energy_bound=least, energy_as_is=exact, witness=None, equipment=None,
               novel=library.impossible()[0] is not None)
    if why:
        out["label"] = "INFEASIBLE"
        return out

    options = model.equipment()
    base = [m for m in options if not m[2]]
    for equipment in [None] + base + [m for m in options if m[2]]:
        machines = model.seed + ([equipment] if equipment else [])
        need, start = dict(model.need), dict(model.start)
        for k, n in (model.bill(equipment) if equipment else {}).items():
            need[k] = need.get(k, 0) + n
        paths, _ = search(start, model.actions(machines), need, limit=2_000 if equipment else LIMIT, keep=3)
        for _, path in paths:
            for patient in ([0, 1, 2] if equipment else [0]):
                commands = schedule(model, path, equipment, patient)
                if commands is not None:
                    out.update(label="SOLVABLE", witness=commands, equipment=equipment)
                    return out
    return out


def main():
    with ProcessPoolExecutor(max_workers=6) as pool, open(sys.argv[1]) as f:
        for out in pool.map(decide, f):
            print(json.dumps(out, sort_keys=True))


if __name__ == "__main__":
    main()
