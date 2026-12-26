#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Decide seed problems (Gate 2) independently of `seeds.rs`.

  seed_oracle.py PROBLEMS.jsonl > TABLE.jsonl    earliest start-up of every seed

Differences from the kernel search, so that a shared mistake is unlikely:

* It never runs a kernel. A workshop is a tuple of numbers and this file states
  again, in a page, what one site without designs, grades or shocks does.
* It does not go tick by tick. It decides only when something new has become
  possible: a job ended, a machine aged, a budget was renewed, or enough energy
  or ore came in for a start that failed for want of it. Any schedule can be
  shifted to the left onto such moments.
* It is best first by time with a bound from critical paths, not breadth first.

For each seed: `time` (earliest tick, or null when no schedule meets the
deadline) and `hopeless` (true when not even unlimited quantities and time help).
There is no search limit.
"""
import heapq
import itertools
import json
import sys
from concurrent.futures import ProcessPoolExecutor

RAW, READY, BROKEN = 0, 1, 2  # machine conditions


def only(effect):
    return (effect, {}) if isinstance(effect, str) else next(iter(effect.items()))


class Shop:
    def __init__(self, problem, seed):
        spec = problem["spec"]
        site = spec["sites"]["site"]
        self.spec, self.goal, self.deadline = spec, problem, problem["deadline"]
        self.kinds, self.epoch = spec["kinds"], spec["epoch"]
        self.goods = sorted(spec["resources"])
        stock, self.energy, known = dict(site["inventory"]), site["energy"], set(site["authorized"])
        machines = []
        for item, n in zip(problem["offer"], seed):
            (what, arg), = item["part"].items()
            if what == "machine":
                # kind, condition, health, precision, built here
                machines += [(arg["kind"], READY, self.kinds[arg["kind"]]["life"], arg["precision"], False)] * n
            elif what == "stock":
                stock[arg["resource"]] = stock.get(arg["resource"], 0) + arg["qty"] * n
            elif what == "energy":
                self.energy += arg["amount"] * n
            elif n:
                known.add(arg["recipe"])
        self.site, self.known = site, sorted(known)
        self.stock = tuple(stock.get(g, 0) for g in self.goods)
        self.machines = tuple(sorted(machines))
        self.fits = sum(self.kinds[m[0]]["space"] for m in machines) <= site["space"]
        self.ground = tuple(sorted((r, v["amount"]) for r, v in site["reserves"].items()))
        self.recipes = {}
        for name in self.known:
            r = spec["recipes"][name]
            effect, arg = only(r["effect"])
            self.recipes[name] = dict(
                r, verb=effect, kind=arg.get("kind"), needs=[(self.goods.index(g), n) for g, n in r["inputs"].items()],
                makes=[(self.goods.index(g), n) for g, n in r["outputs"].items()])
        self.budget = site.get("budgets", {}).get("energy")

    # -- what could ever be ------------------------------------------------
    def hopeless(self):
        """Forward closure over facts; a fact, once true, stays true."""
        facts = {("have", g) for g, n in zip(self.goods, self.stock) if n}
        facts |= {("ore", r) for r, v in self.site["reserves"].items() if v["amount"] or v["regen"]}
        facts |= {("tool", c, p) for k, _, _, p, _ in self.machines for c in self.kinds[k]["capabilities"]}
        if self.energy or any(self.kinds[m[0]]["generates"] for m in self.machines) and self.site["energy_inflow"]:
            facts.add("power")
        rules = []
        for r in self.recipes.values():
            if_ = [("have", self.goods[i]) for i, n in r["needs"]] + [("ore", g) for g in r["extracts"]]
            if_ += ["power"] if r["energy"] else []
            tools = [(u["capability"], u["min_precision"]) for u in r["uses"]]
            then = [("have", self.goods[i]) for i, n in r["makes"]]
            if r["verb"] == "build":
                then.append(("frame", r["kind"]))
            elif r["verb"] == "commission":
                if_.append(("frame", r["kind"]))
                kind = self.kinds[r["kind"]]
                then += [("machine", r["kind"])] + [("tool", c, 10**9) for c in kind["capabilities"]]
                if kind["generates"] and self.site["energy_inflow"]:
                    then.append("power")
            rules.append((if_, tools, then))
        while True:
            size = len(facts)
            for if_, tools, then in rules:
                sharp = all(any(f[0] == "tool" and f[1] == c and f[2] >= p for f in facts) for c, p in tools)
                if sharp and all(f in facts for f in if_):
                    facts.update(then)
            if len(facts) == size:
                break
        return not (all(("have", g) in facts for g in self.goal["stock"])
                    and all(("machine", k) in facts for k in self.goal["machines"]))

    # -- lower bound -------------------------------------------------------
    def tails(self):
        """Least time from now for each missing piece of the goal."""
        makers = {}
        for r in self.recipes.values():
            for i, n in r["makes"]:
                makers.setdefault(self.goods[i], []).append(r["duration"])
            if r["verb"] in ("build", "commission"):
                makers.setdefault((r["verb"], r["kind"]), []).append(r["duration"])
        none = 10**6
        self.product_tail = {g: min(makers.get(g, [none])) for g in self.goal["stock"]}
        self.machine_tail = {k: (min(makers.get(("build", k), [none])), min(makers.get(("commission", k), [none])))
                             for k in self.goal["machines"]}

    def bound(self, now, stock, idle, jobs):
        worst = 0
        for g, n in self.goal["stock"].items():
            if stock[self.goods.index(g)] < n:
                coming = [end - now for end, r, _, _ in jobs if any(self.goods[i] == g for i, _ in self.recipes[r]["makes"])]
                worst = max(worst, min(coming + [self.product_tail[g]]))
        for k, n in self.goal["machines"].items():
            if sum(m[0] == k and m[1] == READY and m[4] for m in idle) + sum(
                    m[0] == k and m[1] == READY and m[4] for j in jobs for m in j[2]) < n:
                build, commission = self.machine_tail[k]
                options = [build + commission]
                options += [commission] * any(m[0] == k and m[1] == RAW for m in idle)
                for end, r, _, target in jobs:
                    if self.recipes[r]["kind"] == k:
                        options.append(end - now + (commission if self.recipes[r]["verb"] == "build" else 0))
                worst = max(worst, min(options))
        return worst

    def done(self, stock, idle, jobs):
        ready = list(idle) + [m for j in jobs for m in j[2]]
        return all(stock[self.goods.index(g)] >= n for g, n in self.goal["stock"].items()) and all(
            sum(m[0] == k and m[1] == READY and m[4] for m in ready) >= n for k, n in self.goal["machines"].items())

    # -- dynamics ----------------------------------------------------------
    def begin(self, state, name):
        """Every distinct way to start a recipe now; and, if only energy,
        ore or a budget is short, the wait until that may have changed."""
        now, energy, spent, ground, stock, idle, jobs = state
        r = self.recipes[name]
        if now + r["duration"] > self.deadline or any(stock[i] < n for i, n in r["needs"]):
            return [], None
        for service, n in r.get("occupies", {}).items():
            held = sum(self.recipes[j[1]].get("occupies", {}).get(service, 0) for j in jobs)
            if n and held + n > self.site.get("infrastructure", {}).get(service, 0):
                return [], None
        if r["verb"] == "build":
            room = self.site["space"] - sum(self.kinds[m[0]]["space"] for m in idle)
            for _, other, tools, target in jobs:
                room -= sum(self.kinds[m[0]]["space"] for m in tools + ((target,) if target else ()))
                room -= self.kinds[self.recipes[other]["kind"]]["space"] if self.recipes[other]["verb"] == "build" else 0
            if room < self.kinds[r["kind"]]["space"]:
                return [], None
        picks = set()
        for combo in itertools.permutations(range(len(idle)), len(r["uses"])):
            if all(idle[i][1] == READY and idle[i][3] >= u["min_precision"]
                   and u["capability"] in self.kinds[idle[i][0]]["capabilities"] for i, u in zip(combo, r["uses"])):
                rest = [m for i, m in enumerate(idle) if i not in combo]
                tools = tuple(idle[i] for i in combo)
                if r["verb"] == "commission":
                    for m in set(rest):
                        if m[0] == r["kind"] and m[1] == RAW:
                            left = list(rest)
                            left.remove(m)
                            picks.add((tools, m, tuple(left)))
                else:
                    picks.add((tools, None, tuple(rest)))
        if not picks:
            return [], None
        waits, below = [], dict(ground)
        if energy < r["energy"]:
            income = self.income(idle, jobs)
            waits.append(-(-(r["energy"] - energy) // income) if income else None)
        for g, n in r["extracts"].items():
            if below.get(g, 0) < n:
                regen = self.site["reserves"].get(g, {}).get("regen", 0)
                waits.append(-(-(n - below.get(g, 0)) // regen) if regen else None)
        if self.budget and r["energy"] and spent + r["energy"] > self.budget["limit"]:
            waits.append(None)  # renewals are always moments of decision
        if waits:
            return [], None if None in waits else max(waits)
        left = list(stock)
        for i, n in r["needs"]:
            left[i] -= n
        ground = tuple((g, n - r["extracts"].get(g, 0)) for g, n in ground)
        spent += r["energy"] if self.budget else 0
        return [(now, energy - r["energy"], spent, ground, tuple(left), rest,
                 tuple(sorted(jobs + ((now + r["duration"], name, tools, target),), key=repr)))
                for tools, target, rest in picks], None

    def income(self, idle, jobs):
        """Tools at work keep generating; frames do not."""
        everything = list(idle) + [m for j in jobs for m in j[2]]
        return min(self.site["energy_inflow"], sum(self.kinds[m[0]]["generates"] for m in everything if m[1] == READY))

    def later(self, state, then):
        """Let time pass to `then`; nothing ends or ages strictly before."""
        now, energy, spent, ground, stock, idle, jobs = state
        energy = min(self.site["energy_store"], energy + self.income(idle, jobs) * (then - now))
        ground = tuple((g, min(self.site["reserves"][g]["capacity"], n + self.site["reserves"][g]["regen"] * (then - now)))
                       for g, n in ground)
        if self.budget and self.budget["period"] and then % self.budget["period"] == 0:
            spent = 0
        stock, idle = list(stock), list(idle)
        running = []
        for job in jobs:
            end, name, tools, target = job
            if end != then:
                running.append(job)
                continue
            r = self.recipes[name]
            for i, n in r["makes"]:
                stock[i] += n
            if r["verb"] == "build":
                idle.append((r["kind"], RAW, self.kinds[r["kind"]]["life"], 1000, True))
            if target:
                idle.append((target[0], READY if target[1] == RAW else target[1], *target[2:]))
            for m, u in zip(tools, r["uses"]):
                health = max(0, m[2] - u["wear"])
                idle.append((m[0], READY if health else BROKEN, health, *m[3:]))
        if then % self.epoch == 0:
            def aged(m):
                health = m[2] if m[1] == BROKEN else max(0, m[2] - self.kinds[m[0]]["ageing"])
                return (m[0], m[1] if health else BROKEN, health, *m[3:])
            idle = [aged(m) for m in idle]
            still = []
            for end, name, tools, target in running:
                tools, target = tuple(map(aged, tools)), aged(target) if target else None
                if any(m[1] == BROKEN for m in tools):
                    idle += tools + ((target,) if target else ())  # the work is lost
                else:
                    still.append((end, name, tools, target))
            running = still
        return (then, energy, spent, ground, tuple(stock), tuple(sorted(idle)), tuple(sorted(running, key=repr)))

    def earliest(self):
        """Least tick at which the goal can hold, or None."""
        self.tails()
        first = (0, self.energy, 0, self.ground, self.stock, self.machines, ())
        if self.done(self.stock, self.machines, ()):
            return 0
        tick = itertools.count()
        heap, seen = [(0, 0, next(tick), first)], {first}

        def push(state):
            if state not in seen:
                seen.add(state)
                due = state[0] + self.bound(state[0], state[4], state[5], state[6])
                if due <= self.deadline:
                    heapq.heappush(heap, (due, -state[0], next(tick), state))

        while heap:
            _, _, _, state = heapq.heappop(heap)
            now, jobs = state[0], state[6]
            if self.done(state[4], state[5], jobs):
                return now
            moments = [j[0] for j in jobs] + [(now // self.epoch + 1) * self.epoch]
            if self.budget and self.budget["period"]:
                moments.append((now // self.budget["period"] + 1) * self.budget["period"])
            for name in self.known:
                after, wait = self.begin(state, name)
                for s in after:
                    push(s)
                if wait:
                    moments.append(now + wait)
            then = min(moments)
            if then <= self.deadline:
                push(self.later(state, then))
        return None


def seeds(problem):
    return itertools.product(*(range(c["most"] + 1) for c in problem["offer"]))


def table(line):
    problem, rows = json.loads(line), []
    for seed in seeds(problem):
        shop = Shop(problem, seed)
        hopeless = not shop.fits or shop.hopeless()
        # The proof is not taken on trust: hopeless seeds are searched as well.
        rows.append(dict(seed=list(seed), hopeless=hopeless, time=shop.earliest() if shop.fits else None))
    return dict(id=problem["id"], rows=rows)


def main():
    with open(sys.argv[1]) as f, ProcessPoolExecutor(max_workers=8) as pool:
        for out in pool.map(table, f):
            print(json.dumps(out, separators=(",", ":")))


if __name__ == "__main__":
    main()
