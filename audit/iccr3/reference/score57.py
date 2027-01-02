#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Round 57: runs one part of the networks, has each judged by network_ref.py
and scores all parts together.

  score57.py run PART OUT MEASURED WORK BINARY   part: small 1024 4096 16384 controls
  score57.py score OUT
What depends on the clock or the machine goes to MEASURED only.
"""
import json
import os
import shutil
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).parent
TOPOLOGIES = ["chain", "ring", "star", "tree", "grid", "random", "small-world", "scale-free", "layered", "clusters"]
DRY = os.environ.get("ROUND57_DRY")
FIRST = 1 if DRY else 5701
# nodes, topologies, seeds, campaigns of the long run
PLAN = {
    "small": [(n, TOPOLOGIES, 1 if DRY else 5, 12) for n in (16, 64, 256)],
    "1024": [(1024, TOPOLOGIES, 1 if DRY else 2, 6)],
    "4096": [(4096, ["grid", "scale-free"] if DRY else TOPOLOGIES, 1, 2)],
    "16384": [(16384, ["scale-free"] if DRY else ["grid", "scale-free"], 1, 2)],
}
CAMPAIGN = ["end", "wanted", "met", "impossible", "unresolved", "plans", "disturbed", "limited_plans", "jobs", "trips",
            "repairs", "aborted", "jobs_at_once", "trips_at_once", "violations"]


def measured(command, **more):
    """Runs a program: exit status, output, seconds and peak memory in MB."""
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, **more) as p:
        text = p.stdout.read()
        error = p.stderr.read().decode()
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
    memory = usage.ru_maxrss / (1 if sys.platform == "darwin" else 1 / 1024) / 1e6
    return p.returncode, text, error, dict(cpu=round(usage.ru_utime + usage.ru_stime, 2), memory_mb=round(memory))


def world(job):
    (topology, nodes, seed, campaigns), work, binary = job
    name = f"{topology}-{nodes}-{seed}"
    where = work / name
    where.mkdir(parents=True)
    args = [binary, "scale", topology, str(nodes), str(seed)]
    code, text, error, cost = measured([*args, str(campaigns), str(where)])
    record = dict(topology=topology, nodes=nodes, seed=seed)
    if code:
        return name, dict(record, crashed=error[-400:]), cost
    (where / "result.json").write_bytes(text)
    result = json.loads(text)
    cost = dict(total=cost, stages={k: round(v, 3) for k, v in json.load(open(where / "timing.json")).items()})
    code, text, error, cost["judge"] = measured([sys.executable, str(HERE / "network_ref.py"), str(where), "full"])
    judge = json.loads(text) if not code else dict(crashed=error[-400:])
    if nodes <= 1024:
        record["crowd_blind"] = json.loads(measured([*args, "quiet", "0"])[1])
    shutil.rmtree(where)
    long = result["long"]
    record.update(size=result["size"], quiet=result["quiet"], judge=judge, long={
        **long, "campaigns": [[c[k] for k in CAMPAIGN] for c in long["campaigns"]]})
    return name, record, cost


def controls(work, binary):
    """What the judge has to refuse: each changes one thing in good evidence."""
    out = {}
    def trial(topology, nodes):
        where = work / f"control-{topology}-{nodes}"
        where.mkdir(parents=True)
        text = subprocess.run([binary, "scale", topology, str(nodes), str(FIRST), "4", str(where)], check=True,
                              capture_output=True).stdout
        (where / "result.json").write_bytes(text)
        return where

    def judged(where):
        code, text, error, _ = measured([sys.executable, str(HERE / "network_ref.py"), str(where), "full"])
        if code:
            return f"refused: {error.strip().splitlines()[-1]}"
        verdict = json.loads(text)
        result = json.load(open(where / "result.json"))
        bad = disagreements(dict(quiet=result["quiet"], judge=verdict, long={
            **result["long"], "campaigns": [[c[k] for k in CAMPAIGN] for c in result["long"]["campaigns"]]}))
        return "refused: " + "; ".join(bad) if bad else "accepted"

    def edit(where, name, change):
        path, lines = where / name, name.endswith("l")
        data = [json.loads(x) for x in open(path)] if lines else json.load(open(path))
        kept = path.read_bytes()
        change(data)
        path.write_text("".join(json.dumps(x) + "\n" for x in data) if lines else json.dumps(data))
        verdict = judged(where)
        path.write_bytes(kept)
        return verdict

    priced, large = trial("random", 16), trial("random", 64)
    out["untouched, 16 sites"], out["untouched, 64 sites"] = judged(priced), judged(large)
    assert json.load(open(priced / "bound.json"))["prices"], "the small control needs a bound from prices"
    def later(d): d["ticks"] += 1
    out["bound one tick later"] = edit(priced, "bound.json", later)
    def cheap(d): d["prices"] = [x for x in d["prices"] if not x[0].startswith("machine")]
    out["machines free, same bound"] = edit(priced, "bound.json", cheap)
    def below(d): d["prices"][0][1] = -d["prices"][0][1]
    out["a negative price"] = edit(priced, "bound.json", below)
    def better(d): d["quiet"]["met"] += 1
    out["one more delivery claimed"] = edit(large, "result.json", better)
    def excused(d):
        c = d["long"]["campaigns"][0]
        c["met"], c["impossible"] = c["met"] - 1, c["impossible"] + 1
    out["a delivery called impossible"] = edit(large, "result.json", excused)
    def sooner(d): d["quiet"]["ticks"] -= 1
    out["finished a tick sooner"] = edit(large, "result.json", sooner)
    def dropped(d): del d[len(d) // 2]
    out["one entry missing"] = edit(large, "journal-long.jsonl", dropped)
    def gift(d): next(x for x in d if "ship" in x["command"])["command"]["ship"]["legs"][0]["resources"]["robot"] = 1
    out["cargo nobody made"] = edit(large, "journal.jsonl", gift)
    return out


def disagreements(r):
    """Where the trial's own account and the judge's differ."""
    if "crashed" in r or "crashed" in r["judge"]:
        return [r.get("crashed") or r["judge"]["crashed"]]
    q, j, bad = r["quiet"], r["judge"], []
    def same(what, a, b):
        if a != b:
            bad.append(f"{what}: {a} is {b}")
    if "refused" in j:
        return [j["refused"]]
    same("met", q["met"], j["served"]["met"])
    same("wanted", q["wanted"], j["served"]["wanted"])
    same("more than wanted", 0, j["served"]["extra"])
    same("ticks", q["ticks"], j["served"]["ticks"])
    same("bound", True, j["bound"]["as_claimed"])
    same("bound ticks", q["bound"], j["bound"]["ticks"])
    same("quiet state", q["state"], j["quiet"][1])
    same("long state", r["long"]["state"], j["long"][1])
    same("campaigns", [c[2:5] for c in r["long"]["campaigns"]], j["campaigns"])
    same("accounted for", q["wanted"], q["met"] + q["impossible"] + q["unresolved"])
    if q["bound"] > q["ticks"]:
        bad.append("faster than possible")
    return bad


def score(out):
    worlds = {}
    for part in PLAN:
        worlds.update(json.load(open(out / f"worlds-{part}.json")))
    planned = {f"{t}-{n}-{FIRST + s}" for rows in PLAN.values() for n, ts, k, _ in rows for t in ts for s in range(k)}
    ran = {k: r for k, r in worlds.items() if "crashed" not in r}
    bad = {k: d for k, r in worlds.items() if (d := disagreements(r))}
    sound = lambda r: (r["long"]["replay_agrees"] and r["long"]["torn"]["agrees"]
                       and r["long"]["torn"]["lines"] == r["long"]["torn"]["recovered"]
                       and r["long"]["stopped_after"] is not None)
    broken = lambda r: r["quiet"]["violations"] + r["long"]["violations"]
    control = json.load(open(out / "controls.json"))
    by_size = {}
    for n in sorted({r["nodes"] for r in ran.values()}):
        here = [r for r in ran.values() if r["nodes"] == n]
        gaps = sorted(r["quiet"]["ticks"] / r["quiet"]["bound"] for r in here)
        laps = [c for r in here for c in r["long"]["campaigns"]]
        total = lambda k: sum(c[CAMPAIGN.index(k)] for c in laps)
        ranged = lambda f: [min(map(f, here)), max(map(f, here))]
        by_size[n] = dict(
            worlds=len(here), topologies=len({r["topology"] for r in here}),
            assets=ranged(lambda r: r["size"]["assets"]), processes=here[0]["size"]["processes"],
            resource_types=here[0]["size"]["resource_types"],
            dependency_edges=ranged(lambda r: r["size"]["dependency_edges"]),
            states=here[0]["size"]["states"], limits=ranged(lambda r: r["size"]["limits"]),
            jobs_at_once=ranged(lambda r: r["quiet"]["jobs_at_once"]),
            trips_at_once=ranged(lambda r: r["quiet"]["trips_at_once"]),
            entries=ranged(lambda r: r["long"]["entries"]),
            gap=dict(median=round(statistics.median(gaps), 3), worst=round(gaps[-1], 3), best=round(gaps[0], 3)),
            bound_from_prices=sum(r["quiet"]["bound"] > r["quiet"]["critical_path"] for r in here),
            quiet={k: sum(r["quiet"][k] for r in here) for k in ("wanted", "met", "impossible", "unresolved")},
            search_limited=sum(r["quiet"]["limited_plans"] > 0 for r in here),
            long={k: total(k) for k in ("wanted", "met", "impossible", "unresolved", "plans", "disturbed",
                                        "limited_plans", "repairs", "aborted")})
        blind = [r["quiet"]["ticks"] / r["crowd_blind"]["ticks"] for r in here if "crowd_blind" in r]
        if blind:
            by_size[n]["against_crowd_blind"] = dict(median=round(statistics.median(blind), 3),
                                                     better=sum(x < 1 for x in blind), worse=sum(x > 1 for x in blind))
    upto = [v for n, v in by_size.items() if n <= 1024]
    checks = {
        "S1 every planned network ran to the end": set(ran) == planned,
        "S2 judge and trial agree on everything": not bad,
        "S3 no invariant broken": not any(broken(r) for r in ran.values()),
        "S4 resumed, torn and replayed worlds are the same world": all(sound(r) for r in ran.values()),
        "S5 every control refused, untouched evidence accepted": all(
            (v == "accepted") == k.startswith("untouched") for k, v in control.items()),
        "S6 at least eight topologies at 16 to 4096 sites": all(
            v["topologies"] >= 8 for n, v in by_size.items() if n <= 4096) and {16, 64, 256, 1024, 4096, 16384} <= set(by_size),
    }
    hypotheses = {
        "H1 nothing unresolved up to 1024 sites": all(
            v["quiet"]["unresolved"] + v["long"]["unresolved"] == 0 for v in upto),
        "H2 median gap at most 2, none above 3, up to 1024 sites": all(
            v["gap"]["median"] <= 2 and v["gap"]["worst"] <= 3 for v in upto),
        "H3 at 1024 sites at most 0.8 of the time of a crowd-blind plan, in the median":
            by_size[1024]["against_crowd_blind"]["median"] <= 0.8,
        "H4 nothing unresolved at 4096 and 16384 sites": all(
            v["quiet"]["unresolved"] + v["long"]["unresolved"] == 0 for n, v in by_size.items() if n > 1024),
        "H5 median gap at most 3 at 4096 and 16384 sites": all(
            v["gap"]["median"] <= 3 for n, v in by_size.items() if n > 1024),
    }
    return dict(checks=checks, hypotheses=hypotheses, by_size=by_size, disagreements=bad, controls=control)


def main():
    if sys.argv[1] == "score":
        out = Path(sys.argv[2])
        result = score(out)
        print(json.dumps(result, indent=1))
        sys.exit(not all(result["checks"].values()))
    part, out, notes, work, binary = sys.argv[2], *map(Path, sys.argv[3:6]), sys.argv[6]
    if part == "controls":
        (out / "controls.json").write_text(json.dumps(controls(work, binary), indent=1) + "\n")
        return
    jobs = [((t, n, FIRST + s, laps), work, binary) for n, ts, seeds, laps in PLAN[part] for t in ts for s in range(seeds)]
    at_once = int(os.environ.get("ROUND57_JOBS", {"small": 8, "16384": 2}.get(part, 4)))
    with ThreadPoolExecutor(at_once) as pool:
        done = list(pool.map(world, jobs))
    lines = [f" {json.dumps(k)}: {json.dumps(r, sort_keys=True)}" for k, r, _ in done]
    (out / f"worlds-{part}.json").write_text("{\n" + ",\n".join(lines) + "\n}\n")
    (notes / f"measured-{part}.json").write_text(
        "{\n" + ",\n".join(f" {json.dumps(k)}: {json.dumps(c)}" for k, _, c in done) + "\n}\n")


if __name__ == "__main__":
    main()
