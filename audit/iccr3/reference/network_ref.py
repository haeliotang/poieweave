#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent judge of a network trial (Round 57). Shares no code with the
Rust planner: what is reachable, the lower bound and what customers got are
derived here from the specification, the prices and the journal alone.

Usage: network_ref.py DIR full|bound|served
  full    also re-executes both journals with the Python kernel
  bound   reachability, bound and deliveries, no re-execution
  served  deliveries only
"""
from __future__ import annotations

import heapq
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import kernel_ref as K  # noqa: E402

HAUL = 20
INF = float("inf")


class Held(dict):
    """Jobs or trips that keep count of who holds which machine."""

    def __init__(self, holds):
        super().__init__()
        self.holds, self.count = holds, Counter()

    def __setitem__(self, key, value):
        super().__setitem__(key, value)
        self.count.update(self.holds(value))

    def pop(self, key):
        value = super().pop(key)
        self.count.subtract(self.holds(value))
        return value


class Network(K.Plant):
    """The reference kernel for many sites: same rules, no looking through the
    whole world for what stands at one site. Machines never move here."""

    def __init__(self, spec):
        super().__init__(spec)
        self.jobs = Held(lambda j: {*j["tools"], j["target"]} - {None})
        self.trips = Held(lambda t: {t["vehicle"]})
        self.here = defaultdict(list)
        for ident, asset in self.assets.items():
            self.here[asset["site"]].append(ident)
        self.roads = {(x["from"], x["to"]): x for x in reversed(spec["links"])}
        self.power = {}

    def holders(self, asset):
        return self.jobs.count[asset] + self.trips.count[asset]

    def depart(self, leg):
        # Same rules, shown the one road asked for. kernel_ref.py stays as it
        # is: Round 45 names its mutants by line of that file.
        whole, road = self.spec, self.roads.get((leg["from"], leg["to"]))
        self.spec = {**whole, "links": [road] if road else []}
        try:
            return super().depart(leg)
        finally:
            self.spec = whole

    def standing(self, site):
        return [self.assets[i] for i in self.here[site] if i in self.assets]

    def room(self, site):
        used = sum(self.spec["kinds"][a["kind"]]["space"] for a in self.standing(site))
        return self.spec["sites"][site]["space"] - used

    def dispatch(self, legs):
        # A refusal ends the audit, so nothing has to be put back.
        K.need(legs and not any(leg.get("assets") for leg in legs), "no consignment, or a machine on the road")
        return [self.depart(leg) for leg in legs]

    def breakdown(self, ident, cause, log):
        self.power.pop(self.assets[ident]["site"], None)
        super().breakdown(ident, cause, log)

    def remove(self, ident, cause, log):
        self.power.pop(self.assets[ident]["site"], None)
        return super().remove(ident, cause, log)

    def finish(self, ident, log):
        self.power.pop(self.jobs[ident]["site"], None)
        super().finish(ident, log)

    def accumulate(self, span):
        for name, decl in self.spec["sites"].items():
            site = self.sites[name]
            if name not in self.power:
                live = [self.spec["kinds"][a["kind"]] for a in self.standing(name) if a["status"] == "available"]
                self.power[name] = sum(k["generates"] for k in live), sum(k["stores"] for k in live)
            made, stores = self.power[name]
            supply = min(made, decl["energy_inflow"]) * (K.PPM - self.worst(name, "energy")) // K.PPM
            gain = min(supply * span, max(0, decl["energy_store"] + stores - site["energy"]))
            site["energy"] += gain
            site["energy_ledger"]["generated"] += gain
            for r, reserve in decl["reserves"].items():
                rate = reserve["regen"] * (K.PPM - self.worst(name, "regen")) // K.PPM
                gain = max(0, min(rate * span, reserve["capacity"] - site["reserves"][r]))
                if gain:
                    site["reserves"][r] += gain
                    site["regenerated"][r] = site["regenerated"].get(r, 0) + gain
                    self.mass["regenerated_g"] += self.grams({r: gain})


def replay(spec, path, pause=None):
    """Every event, the hash chain and the books; the state at the end.
    `pause` maps entry numbers to what is asked of the world there."""
    plant, chain, seq = Network(spec), K.digest(spec), 0
    for line in open(path):
        entry = json.loads(line)
        seq += 1
        try:
            events = plant.execute(entry["command"])
        except K.Rejected as why:
            raise AssertionError(f"entry {seq}: the reference refuses: {why}")
        assert events == entry["events"], f"entry {seq}: events diverge"
        chain = K.digest([chain, seq, entry["command"], events])
        assert entry["seq"] == seq and entry["chain"] == chain, f"entry {seq}: chain broken"
        if pause and seq in pause:
            pause[seq](plant)
        if seq % 5000 == 0:
            plant.check_books()
    plant.check_books()
    return seq, K.digest(plant.export())


class Map:
    """Who can make and carry what, read from the specification."""

    def __init__(self, spec, kinds_at=None):
        self.spec = spec
        kinds_at = kinds_at or (lambda site: Counter(a["kind"] for a in spec["sites"][site]["assets"]))
        able = {c: k for k, v in spec["kinds"].items() for c in v["capabilities"]}
        makes = {n: r for n, r in spec["recipes"].items()
                 if r["effect"] == "transform" and not r.get("exports") and len(r["uses"]) == 1}
        self.made = defaultdict(list)   # site -> (recipe, product, pieces, machine kind)
        self.uses = defaultdict(list)   # site, good -> index into made[site]
        self.lorries = {}
        for site, decl in spec["sites"].items():
            kinds = kinds_at(site)
            self.lorries[site] = kinds["truck"]
            for name in decl["authorized"]:
                rec = makes.get(name)
                if rec and kinds[able[rec["uses"][0]["capability"]]]:
                    (product, pieces), = rec["outputs"].items()
                    for good in rec["inputs"]:
                        self.uses[site, good].append(len(self.made[site]))
                    self.made[site].append((rec, product, pieces, able[rec["uses"][0]["capability"]]))
        self.out, self.into = defaultdict(list), defaultdict(list)
        for road in spec["links"]:
            if self.lorries[road["from"]]:
                self.out[road["from"]].append(road)
                self.into[road["to"]].append(road)

    def least(self, batch, trip, whole, stock=()):
        """Least label of each good at each site. `whole`: a batch costs all
        its inputs; otherwise it waits for the latest. Rounds down."""
        label, heap, seen = {}, [(0, s) for s in stock], {}
        for site, made in self.made.items():
            for i, (rec, product, pieces, kind) in enumerate(made):
                if not rec["inputs"]:
                    heap.append((batch(site, rec, kind) // (pieces if whole else 1), (product, site)))
        heapq.heapify(heap)
        while heap:
            cost, at = heapq.heappop(heap)
            if at in label:
                continue
            label[at] = cost
            good, site = at
            for road in self.out[site]:
                if (good, road["to"]) not in label:
                    heapq.heappush(heap, (cost + trip(road), (good, road["to"])))
            for i in self.uses.get((site, good), ()):
                rec, product, pieces, kind = self.made[site][i]
                n, sofar = seen.get((site, i), (0, 0))
                sofar = sofar + cost * rec["inputs"][good] if whole else max(sofar, cost)
                seen[site, i] = n + 1, sofar
                if n + 1 == len(rec["inputs"]) and (product, site) not in label:
                    total = (sofar + batch(site, rec, kind)) // (pieces if whole else 1)
                    heapq.heappush(heap, (total, (product, site)))
        return label

    def last(self, wanted):
        """Least time from having a good somewhere to its being used up."""
        makers, out = defaultdict(list), {}
        for site, made in self.made.items():
            for rec, product, _, _ in made:
                makers[product, site].append(rec)
        heap = [(1, at) for at in wanted]
        heapq.heapify(heap)
        while heap:
            t, at = heapq.heappop(heap)
            if at in out:
                continue
            out[at] = t
            good, site = at
            for road in self.into[site]:
                heapq.heappush(heap, (t + road["delay"], (good, road["from"])))
            for rec in makers.get(at, ()):
                for x in rec["inputs"]:
                    heapq.heappush(heap, (t + rec["duration"], (x, site)))
        return out


def bound(spec, demands, proof):
    """No schedule serves every customer that can be served sooner.

    Critical path: even with unlimited machines. Prices: a machine gives one
    tick of work per tick, but none before its first input can be there nor
    after its last product can be of use; the same for lorries; energy and
    reserves give what they hold and what flows in. What the demands cost at
    these prices has to be paid from that."""
    net, sites = Map(spec), sorted(spec["sites"])
    want = Counter()
    for d in demands:
        want[d["resource"], sites[d["site"]]] += d["pieces"]
    first = net.least(lambda s, r, k: r["duration"], lambda x: x["delay"], False)
    never = [i for i, d in enumerate(demands) if (d["resource"], sites[d["site"]]) not in first]
    want = {at: n for at, n in want.items() if at in first}
    path = max(first[at] + 1 for at in want)
    out = dict(reached=len(first), impossible=never, critical_path=path, ticks=path)
    price = dict(proof["prices"])
    if not price:
        return out
    assert all(p >= 0 for p in price.values()), "negative price"
    of = lambda what: price.get(what, 0)

    def batch(site, rec, kind):
        drawn = sum(n * of(f"reserve/{site}/{r}") for r, n in rec["extracts"].items())
        return rec["duration"] * of(f"machine/{site}/{kind}") + rec["energy"] * of(f"energy/{site}") + drawn

    trip = lambda x: x["delay"] * of(f"lorries/{x['from']}") + x["energy_per_kg"] * of(f"energy/{x['from']}")
    worth = net.least(batch, trip, True)
    last = net.last(want)
    idle = defaultdict(lambda: INF)
    for site, made in net.made.items():
        for rec, product, _, kind in made:
            ready = max((first.get((x, site), INF) for x in rec["inputs"]), default=0)
            key = f"machine/{site}/{kind}"
            idle[key] = min(idle[key], ready + last.get((product, site), INF))
    for site, roads in net.out.items():
        for road in roads:
            for good in spec["resources"]:
                key = f"lorries/{site}"
                idle[key] = min(idle[key], first.get((good, site), INF) + last.get((good, road["to"]), INF))
    income, free, known = 0, 0, set()
    for site, decl in spec["sites"].items():
        entries = [(f"energy/{site}", decl["energy"], decl["energy_inflow"], 0)]
        entries += [(f"reserve/{site}/{r}", v["amount"], v["regen"], 0) for r, v in decl["reserves"].items()]
        entries.append((f"lorries/{site}", 0, HAUL * net.lorries[site], min(path, idle[f"lorries/{site}"])))
        for kind, n in Counter(a["kind"] for a in decl["assets"]).items():
            key = f"machine/{site}/{kind}"
            if of(key):
                assert n * spec["kinds"][kind]["slots"] == 1, "one machine of a kind at a site"
                entries.append((key, 0, 1, min(path, idle[key])))
        for key, start, rate, wait in entries:
            known.add(key)
            if of(key):
                income += rate * of(key)
                free += start * of(key) - rate * of(key) * wait
    assert set(price) <= known, "a price for nothing"
    # Initial kits are no ingredient of anything a customer wants.
    assert all(set(decl["inventory"]) <= {"kit"} for decl in spec["sites"].values())
    assert all("kit" not in r["inputs"] for m in net.made.values() for r, _, _, _ in m)
    surplus = sum(n * worth[at] for at, n in want.items()) - free
    out["ticks"] = max(path, -(-surplus // income))
    return out


def served(spec, demands, path):
    """Who got what, and when the last one did, from the events alone."""
    sites, where, got, last, done = sorted(spec["sites"]), {}, Counter(), 0, Counter()
    most = running = 0
    for line in open(path):
        entry = json.loads(line)
        start = entry["command"].get("start")
        for event in entry["events"]:
            (name, body), = event.items()
            done[name] += 1
            if name == "job_started":
                where[body["job"]] = start["site"], start["recipe"]
                running += 1
                most = max(most, running)
            elif name in ("job_completed", "job_aborted"):
                site, recipe = where.pop(body["job"])
                running -= 1
                if name == "job_completed" and recipe.startswith("use-"):
                    got[site, recipe[4:]] += 1
                    last = body["tick"]
    want = Counter()
    for d in demands:
        want[sites[d["site"]], d["resource"]] += d["pieces"]
    return dict(wanted=sum(want.values()), met=sum(min(n, got[k]) for k, n in want.items()),
                extra=sum(max(0, n - want[k]) for k, n in got.items()), ticks=last,
                jobs=done["job_started"], trips=done["shipped"], aborted=done["job_aborted"], jobs_at_once=most)


def campaigns(spec, asked, laps):
    """At the end of every campaign: what each customer got since it began, and
    whether the rest was beyond reach even with every road open and every
    machine repaired that can be."""
    sites, verdicts, before = sorted(spec["sites"]), [], Counter()

    def look(demands):
        def at(plant):
            got = Counter({(r, s): n for s, v in plant.sites.items() for r, n in v["exported"].items()})
            mended = lambda a: a["status"] == "available" or a["max_health"] > spec["kinds"][a["kind"]]["fatigue"]
            net = Map(spec, lambda site: Counter(a["kind"] for a in plant.standing(site) if mended(a)))
            stock = {(r, s) for s, v in plant.sites.items() for r in v["lots"] if r != "kit"}
            stock |= {(r, t["to"]) for t in plant.trips.values() for r in t["lots"]}
            first = net.least(lambda s, r, k: r["duration"], lambda x: x["delay"], False, stock)
            out = Counter()
            for d in demands:
                key = d["resource"], sites[d["site"]]
                met = min(d["pieces"], got[key] - before[key])
                out["met"] += met
                out["unresolved" if key in first else "impossible"] += d["pieces"] - met
            before.clear()
            before.update(got)
            verdicts.append([out["met"], out["impossible"], out["unresolved"]])
        return at

    return {lap["entries"]: look(d) for d, lap in zip(asked, laps)}, verdicts


def main():
    where, depth = Path(sys.argv[1]), sys.argv[2]
    read = lambda name: json.load(open(where / name))
    spec, demands, proof = read("spec.json"), read("demands.json"), read("bound.json")
    out = dict(served=served(spec, demands, where / "journal.jsonl"))
    if depth != "served":
        out["bound"] = bound(spec, demands, proof)
        out["bound"]["as_claimed"] = all(out["bound"][k] == proof[k] for k in
                                         ("ticks", "critical_path", "impossible", "reached"))
    if depth == "full":
        try:
            out["quiet"] = replay(spec, where / "journal.jsonl")
            long, laps = read("spec-long.json"), read("result.json")["long"]["campaigns"]
            pause, out["campaigns"] = campaigns(long, read("demands-long.json"), laps)
            out["long"] = replay(long, where / "journal-long.jsonl", pause)
        except AssertionError as why:
            out["refused"] = str(why)
    print(json.dumps(out))


if __name__ == "__main__":
    main()
