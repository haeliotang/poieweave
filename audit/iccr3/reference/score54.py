#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 54 against audit/iccr3/round54/PREREG.md.

  score54.py RESULTS_DIR WORK_DIR KERNEL_BINARY

Runs the demonstrations and the negative controls on both implementations,
then judges the registered checks and hypotheses.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

import sustain_ref
from sustain_ref import Rejected


def kernel(run, *args):
    """(parsed output or None, exit code) of the Rust side."""
    done = subprocess.run([run, "sustain", *map(str, args)], capture_output=True, text=True)
    try:
        return json.loads(done.stdout), done.returncode
    except json.JSONDecodeError:
        return None, done.returncode


def reference(spec, lasso, laps, strict=True):
    try:
        return sustain_ref.check(spec, lasso, laps, strict)
    except Rejected as why:
        return {"refused": str(why)}


def lap_of(refusal):
    found = re.match(r"lap (\d+) refused", (refusal or {}).get("refused", ""))
    return int(found.group(1)) if found else None


def demonstrations(out, work, run):
    cases = json.loads((out / "cases.json").read_text())
    spec = lambda name, where="cases": json.loads((work / where / name / "spec.json").read_text())
    path = lambda name, where="cases": work / where / name / "spec.json"

    def lasso_file(name, lasso):
        (work / f"{name}.json").write_text(json.dumps(lasso))
        return work / f"{name}.json"

    demo = {}
    # graded: the twin's lasso, called dominating, where grades differ.
    twin = dict(cases["plain-twin"]["lasso"], kind="dominating")
    f = lasso_file("twin-dominating", twin)
    strict, code = kernel(run, "check", path("graded"), f, 40)
    loose, _ = kernel(run, "replay", path("graded"), f, 40)
    first, _ = kernel(run, "replay", path("graded"), f, 1)
    demo["graded"] = dict(
        kernel_refuses_certificate=strict is None and code != 0,
        reference_refuses_certificate="refused" in reference(spec("graded"), twin, 40),
        first_lap_looks_closed=first is not None and "refused" not in first
        and "refused" not in reference(spec("graded"), twin, 1, strict=False),
        kernel_lap_refused=lap_of(loose), reference_lap_refused=lap_of(reference(spec("graded"), twin, 40, strict=False)),
        accepted_on_the_plain_twin="refused" not in reference(spec("plain-twin"), twin, 40))
    # slag: the dominating lasso is not an exact one.
    slag = dict(cases["slag"]["lasso"], kind="exact")
    demo["slag"] = dict(
        growth=cases["slag"]["proof"]["growth"],
        not_exact=kernel(run, "check", path("slag"), lasso_file("slag-exact", slag), 3)[1] != 0
        and "refused" in reference(spec("slag"), slag, 3))
    # deep: a finite run of the base lasso on a reserve that does not seep back.
    base = cases["base"]["lasso"]
    f = lasso_file("base", base)
    mine, _ = kernel(run, "endure", path("deep", "aside"), f, 100000)
    theirs = sustain_ref.endure(spec("deep", "aside"), base, 100000)
    same = mine is not None and all(mine[k] == theirs[k] for k in ("laps", "units", "ticks"))
    demo["deep"] = dict(laps=theirs["laps"], units=theirs["units"], ticks=theirs["ticks"], stopped=theirs["refusal"] is not None,
                        implementations_agree=same)
    # idle: the sustainable base world, after waiting until its machine died.
    late = dict(base, prefix=["wait"] * 13)
    mine, _ = kernel(run, "endure", path("base"), lasso_file("idle", late), 5)
    theirs = sustain_ref.endure(spec("base"), late, 5)
    demo["idle"] = dict(laps=theirs["laps"], units=theirs["units"], implementations_agree=mine is not None and mine["laps"] == theirs["laps"])
    return demo


def controls(out, work, run):
    """Certificates spoilt on purpose must be refused by both sides."""
    tried = refused = 0
    for where in ("grid", "cases"):
        for name, found in sorted(json.loads((out / f"{where}.json").read_text()).items()):
            if not found["lasso"]:
                continue
            spec_path = work / where / name / "spec.json"
            spec, lasso = json.loads(spec_path.read_text()), found["lasso"]
            spoilt = [dict(lasso, cycle=lasso["cycle"][:-1]), dict(lasso, cycle=lasso["cycle"][1:]),
                      dict(lasso, prefix=lasso["prefix"] + ["wait"]), dict(lasso, cycle=["wait"] * len(lasso["cycle"]))]
            for n, bad in enumerate(spoilt):
                f = work / "spoilt.json"
                f.write_text(json.dumps(bad))
                tried += 1
                both = kernel(run, "check", spec_path, f, 3)[1] != 0 and "refused" in reference(spec, bad, 3)
                # A lasso with a wait added in front may be another valid lasso; it counts if both sides agree.
                agree = (kernel(run, "check", spec_path, f, 3)[1] == 0) == ("refused" not in reference(spec, bad, 3))
                refused += both if n != 2 else agree
    # A refuted world passed off as sustainable, and a verdict altered.
    grid = json.loads((out / "grid.json").read_text())
    dead = next(name for name, found in sorted(grid.items()) if found["verdict"] == "UNSUSTAINABLE")
    alive = next(found for name, found in sorted(grid.items()) if found["verdict"] == "SUSTAINABLE")
    spec = json.loads((work / "grid" / dead / "spec.json").read_text())
    borrowed = "refused" in reference(spec, alive["lasso"], 3)
    forged = work / "forged" / dead
    forged.mkdir(parents=True)
    (forged / "spec.json").write_text(json.dumps(spec))
    (forged / "analysis.json").write_text(json.dumps(dict(grid[dead], verdict="SUSTAINABLE", lasso=alive["lasso"], proof=alive["proof"])))
    caught = bool(sustain_ref.compare(forged, grid[dead]["k"])[3])
    return dict(spoilt_lassos=tried, handled_alike_and_refused=refused, borrowed_lasso_refused=borrowed, forged_verdict_caught=caught)


def parameters(name):
    life, mass, regen, space = (int(part[1:]) for part in name.split("-"))
    return life, mass, regen, space


def phase(grid):
    """Critical life per (mass, regen, space), and the monotonicity hypotheses."""
    verdict = {parameters(name): found["verdict"] for name, found in grid.items()}
    most = {parameters(name): found["most_units"] for name, found in grid.items()}
    good, bad = "SUSTAINABLE", "UNSUSTAINABLE"
    worse = lambda a, b: verdict[a] == good and verdict[b] == bad  # b should not be worse than a
    pairs = lambda step: [(a, step(a)) for a in verdict if step(a) in verdict]
    broken = dict(
        life=[(a, b) for a, b in pairs(lambda p: (p[0] + 1, *p[1:])) if worse(a, b)],
        regen=[(a, b) for a, b in pairs(lambda p: (p[0], p[1], p[2] + 1, p[3])) if worse(a, b)],
        mass=[(a, b) for a, b in pairs(lambda p: (p[0], p[1] - 1, p[2], p[3])) if worse(a, b)],
        space=[(a, b) for a, b in pairs(lambda p: (p[0], p[1], p[2], p[3] + 1)) if worse(a, b)],
        most_units=[(a, b) for a, b in pairs(lambda p: (p[0] + 1, *p[1:]))
                    if verdict[a] == verdict[b] == bad and most[b] < most[a]])
    critical = {}
    for mass, regen, space in sorted({p[1:] for p in verdict}):
        lives = sorted(p[0] for p in verdict if p[1:] == (mass, regen, space))
        first = next((l for l in lives if verdict[l, mass, regen, space] == good), None)
        open_below = [l for l in lives if verdict[l, mass, regen, space] == "UNDECIDED" and (first is None or l < first)]
        critical[f"m{mass}-r{regen}-s{space}"] = dict(critical_life=first, scanned=[lives[0], lives[-1]], undecided_below=open_below)
    return critical, broken


def main():
    out, work, run = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    load = lambda name: json.loads((out / name).read_text())
    grid, cases, k8 = load("grid.json"), load("cases.json"), load("k8.json")
    verify = {s: load(f"verify-{s}.json") for s in ("grid", "cases", "k8")}
    lemmas = {s: load(f"lemmas-{s}.json") for s in ("grid", "cases")}
    closure = {**load("closure-grid.json"), **load("closure-cases.json")}
    deep_closed = load("closure-aside.json")["deep"]
    demo, control = demonstrations(out, work, run), controls(out, work, run)
    critical, broken = phase(grid)
    every = {**grid, **cases}
    count = lambda worlds, v: sum(found["verdict"] == v for found in worlds.values())
    proven = lambda f: f["lasso"] is not None and f["proof"] is not None and f["proof"]["units_per_lap"] >= 1
    c = cases
    as_registered = (
        c["base"]["verdict"] == c["plain-twin"]["verdict"] == "SUSTAINABLE" and c["base"]["lasso"]["kind"] == "exact"
        and c["slag"]["verdict"] == "SUSTAINABLE" and c["slag"]["lasso"]["kind"] == "dominating"
        and set(c["slag"]["proof"]["growth"]) == {"bench/slag"} and demo["slag"]["not_exact"]
        and c["rationed"]["verdict"] == "SUSTAINABLE" and not c["rationed"]["plain"] and c["rationed"]["lasso"]["kind"] == "exact"
        and c["graded"]["verdict"] == "UNDECIDED" and not c["graded"]["plain"]
        and c["hoard"]["verdict"] == "UNSUSTAINABLE" and c["hoard"]["attained"] and closure["hoard"] == 0
        and k8["hoard"]["verdict"] == "UNDECIDED")
    g = demo["graded"]
    checks = {
        "S1 144 grid worlds and 6 cases analysed": len(grid) == 144 and len(cases) == 6,
        "S2 the reference rebuilds every graph and replays every lasso": all(
            v["verdict"] == "AGREE" for v in verify.values()) and verify["grid"]["worlds"] == 144 and verify["cases"]["worlds"] == 6,
        "S3 no verdict without its certificate": all(
            proven(f) if f["verdict"] == "SUSTAINABLE" else f["lasso"] is None and (f["verdict"] != "UNSUSTAINABLE" or (f["plain"] and f["most_units"] is not None))
            for f in every.values()),
        "S4 the lemmas survive every comparison": all(
            not l["violations"] and l["states_of_one_shape_compared"] > 0 and l["moves_replayed_with_more_stock"] > 0 for l in lemmas.values())
            and lemmas["grid"]["worlds"] == 144 and lemmas["cases"]["worlds"] == 6,
        "S5 no world refuted by closure is called sustainable": all(
            closure[name] > 0 for name, f in every.items() if f["verdict"] == "SUSTAINABLE"),
        "S6 the cases behave as registered": as_registered,
        "S7 more stock is no proof where grades differ": g["kernel_refuses_certificate"] and g["reference_refuses_certificate"]
            and g["first_lap_looks_closed"] and g["accepted_on_the_plain_twin"]
            and g["kernel_lap_refused"] is not None and g["kernel_lap_refused"] == g["reference_lap_refused"] >= 2,
        "S8 a long run is no proof": demo["deep"]["ticks"] > 10000 and demo["deep"]["stopped"] and demo["deep"]["implementations_agree"]
            and deep_closed == 0 and demo["idle"]["laps"] == 0 and demo["idle"]["implementations_agree"],
        "S9 spoilt certificates are refused by both implementations": control["spoilt_lassos"] > 0
            and control["handled_alike_and_refused"] == control["spoilt_lassos"] and control["borrowed_lasso_refused"]
            and control["forged_verdict_caught"],
    }
    refuted_though_closed = sorted(name for name, f in grid.items() if f["verdict"] == "UNSUSTAINABLE" and closure[name] > 0)
    lives = [v["critical_life"] for v in critical.values()]
    hypotheses = {
        "H1 a longer life never hurts": not broken["life"],
        "H2 a faster reserve never hurts": not broken["regen"],
        "H3 a lighter machine never hurts": not broken["mass"],
        "H4 a third place never hurts": not broken["space"],
        "H5 closure sees no boundary: every grid world is closed": all(closure[name] > 0 for name in grid),
        "H6 every grid world is decided": count(grid, "UNDECIDED") == 0,
        "H7 among refuted worlds a longer life never serves less": not broken["most_units"],
        "H8 the critical life lies between 8 and 11 everywhere": all(l is not None and 8 <= l <= 11 for l in lives),
    }
    rate = lambda f: [f["proof"]["units_per_lap"], f["proof"]["lap_ticks"]]
    print(json.dumps(dict(
        schema="poie.iccr3-round54-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks, hypotheses=hypotheses,
        grid={v: count(grid, v) for v in ("SUSTAINABLE", "UNSUSTAINABLE", "UNDECIDED")},
        shapes=dict(grid=sum(f["states"] for f in grid.values()), cases=sum(f["states"] for f in cases.values()),
                    largest=max(f["states"] for f in every.values()), saturated=sum(f["saturated"] for f in every.values())),
        lassos={kind: sum(1 for f in every.values() if f["lasso"] and f["lasso"]["kind"] == kind) for kind in ("exact", "dominating")},
        refuted_though_closed=len(refuted_though_closed), critical_life=critical,
        violations={k: [[list(a), list(b)] for a, b in v] for k, v in broken.items()},
        most_units_of_refuted={name: f["most_units"] for name, f in sorted(grid.items()) if f["verdict"] == "UNSUSTAINABLE"},
        lap_rate_units_per_ticks={name: rate(f) for name, f in sorted(every.items()) if f["proof"]},
        cases={name: dict(verdict=f["verdict"], plain=f["plain"], states=f["states"], most_units=f["most_units"],
                          lasso=f["lasso"] and f["lasso"]["kind"]) for name, f in sorted(cases.items())},
        hoard_at_k8=k8["hoard"]["verdict"], demonstrations=demo, controls=control, lemmas=lemmas, reference=verify), indent=1))


if __name__ == "__main__":
    main()
