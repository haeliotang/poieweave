#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""After Round 57 was scored: what was behind the demands left unresolved?

The closure of Round 57 asks whether a good can be had, not how much of it.
Here quantities count: a good that nobody can make any more is finite, and a
recipe that needs more of it for one batch than the whole network holds is
dead. Dead recipes are removed until nothing changes; a demand that is then
out of reach is impossible, and this is a proof.

Usage: after57.py RESULTS WORK BINARY    (every network with something unresolved)
"""
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import network_ref as N  # noqa: E402


def finite(spec, plant):
    """Who can have what, once recipes short of finite goods are struck out;
    and those recipes with what they are short of."""
    mended = lambda a: a["status"] == "available" or a["max_health"] > spec["kinds"][a["kind"]]["fatigue"]
    total, at = Counter(), set()
    for site, v in plant.sites.items():
        for good, lots in v["lots"].items():
            total[good] += sum(x["qty"] for x in lots)
            at.add((good, site))
    assert not plant.jobs and not plant.trips, "something is still moving"
    dead, short = set(), {}
    names = {id(r): n for n, r in spec["recipes"].items()}
    while True:
        net = N.Map(spec, lambda site: Counter(a["kind"] for a in plant.standing(site) if mended(a)))
        for site, made in net.made.items():
            kept = [m for m in made if names[id(m[0])] not in dead]
            net.made[site] = kept
            for good in {g for s, g in net.uses if s == site}:
                net.uses[site, good] = [i for i, m in enumerate(kept) if good in m[0]["inputs"]]
        first = net.least(lambda s, r, k: r["duration"], lambda x: x["delay"], False, at)
        made = {p for s, ms in net.made.items() for r, p, _, _ in ms if all((g, s) in first for g in r["inputs"])}
        more = {n: {g: [k, total[g]] for g, k in r["inputs"].items() if g not in made and total[g] < k}
                for n, r in spec["recipes"].items() if n not in dead and len(r["uses"]) == 1}
        more = {n: g for n, g in more.items() if g}
        if not more:
            return first, short
        dead |= set(more)
        short.update({n: g for n, g in more.items() if all(k[1] for k in g.values()) or n not in short})


def main():
    results, work, binary = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    out, tally = {}, Counter()
    for name, r in json.load(open(results / "worlds-small.json")).items():
        laps = r["long"]["campaigns"]
        if not any(c[4] for c in laps):
            continue
        where = work / name
        where.mkdir(parents=True)
        subprocess.run([binary, "scale", r["topology"], str(r["nodes"]), str(r["seed"]), str(len(laps)), str(where)],
                       check=True, capture_output=True)
        read = lambda n: json.load(open(where / n))
        spec, asked, rows, before = read("spec-long.json"), read("demands-long.json"), [], Counter()
        sites, entries = sorted(spec["sites"]), [json.loads(x) for x in open(where / "journal-long.jsonl")]
        plant, done = N.Network(spec), 0
        ends = ends_of(entries, [c[0] for c in laps])
        for demands, lap, end in zip(asked, laps, ends):
            for e in entries[done:end]:
                assert plant.execute(e["command"]) == e["events"]
            done = end
            first, short = finite(spec, plant)
            got = Counter({(g, s): n for s, v in plant.sites.items() for g, n in v["exported"].items()})
            never = open_ = 0
            for d in demands:
                key = d["resource"], sites[d["site"]]
                rest = d["pieces"] - min(d["pieces"], got[key] - before[key])
                open_ += rest
                never += rest if key not in first else 0
            before = got
            assert open_ == lap[3] + lap[4], "another campaign than the one scored"
            rows.append(dict(missing=open_, impossible_then=lap[3], impossible_by_quantity=never, struck=short))
            tally["unresolved then"] += lap[4]
            tally["unresolved now"] += open_ - never
        gone = Counter(a["asset_retired"]["asset"] for e in entries for a in e["events"] if "asset_retired" in a)
        out[name] = dict(machines_destroyed=len(gone), campaigns=rows)
    print(json.dumps(dict(after_scoring=True, networks=out, pieces=tally), indent=1))


def ends_of(entries, ticks):
    """Number of entries up to and including the one that reached each tick."""
    at, out = {}, []
    for i, e in enumerate(entries):
        if "advance" in e["command"]:
            at[e["command"]["advance"]["to"]] = i + 1
    for t in ticks:
        out.append(at[t])
    return out


if __name__ == "__main__":
    main()
