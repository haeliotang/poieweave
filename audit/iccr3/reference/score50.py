#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 50 against audit/iccr3/round50/PREREG.md.

  score50.py PROBLEMS ANSWERS LIMITED TABLE TRIALS

Everything the kernel search concluded is derived again here from the
independent table; every schedule runs on the reference executor.
"""
import json
import sys
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from math import comb

from limits_ref import Plant, Rejected

MEASURES = ["equipment", "mass_g", "energy", "cost", "dependencies", "time"]
WORKS, OPEN = "EXECUTABLY_REACHABLE", "STRUCTURALLY_REACHABLE"
NO = {"PROVEN_INFEASIBLE", "INFEASIBLE_WITHIN_BOUND"}


def read(path):
    with open(path) as f:
        return [json.loads(line) for line in f]


def world(problem, seed):
    """The site with a seed delivered; built here, not taken from the kernel."""
    spec = json.loads(json.dumps(problem["spec"]))
    site = spec["sites"]["site"]
    for item, n in zip(problem["offer"], seed):
        (what, arg), = item["part"].items()
        if not n:
            continue
        if what == "machine":
            site["assets"] += [dict(arg)] * n
        elif what == "stock":
            site["inventory"][arg["resource"]] = site["inventory"].get(arg["resource"], 0) + arg["qty"] * n
        elif what == "energy":
            site["energy"] += arg["amount"] * n
        else:
            site["authorized"] = sorted({*site["authorized"], arg["recipe"]})
    return spec


def price(problem, seed):
    p = dict.fromkeys(MEASURES[:5], 0)
    for item, n in zip(problem["offer"], seed):
        (what, arg), = item["part"].items()
        if what == "machine":
            p["equipment"] += n
            p["mass_g"] += n * problem["spec"]["kinds"][arg["kind"]]["mass_g"]
        elif what == "stock":
            p["mass_g"] += n * arg["qty"] * problem["spec"]["resources"][arg["resource"]]["mass_g"]
        elif what == "energy":
            p["energy"] += n * arg["amount"]
        p["cost"] += n * item["cost"]
        p["dependencies"] += n > 0
    return p


def reached(problem, plant):
    stock = lambda r: sum(lot["qty"] for lot in plant.sites["site"]["lots"].get(r, []))
    ready = Counter(a["kind"] for a in plant.assets.values() if a["status"] == "available" and a["generation"] > 0)
    return all(stock(r) >= n for r, n in problem["stock"].items()) and all(
        ready[k] >= n for k, n in problem["machines"].items())


def run(problem, spec, commands):
    """Tick at which the goal first holds, or None."""
    plant = Plant(spec)
    if reached(problem, plant):
        return 0
    try:
        for command in commands:
            if "advance" not in command:
                plant.execute(command)
                continue
            while plant.now < command["advance"]["to"]:
                plant.execute({"advance": {"to": plant.now + 1}})
                if reached(problem, plant):
                    plant.check_books()
                    return plant.now
    except (Rejected, KeyError):
        pass
    return None


def pick(rows, finding, value, unknown=False):
    """Best verdict, derived again from per-seed findings."""
    fine = [r for r in rows if finding(r) == WORKS]
    undecided = [r for r in rows if finding(r) == OPEN]
    if fine:
        least = min(value(r) for r in fine)
        first = next(r for r in fine if value(r) == least)
        worse = any(unknown or value(r) < least for r in undecided)
        return dict(verdict="FEASIBLE" if worse else "PROVEN_MINIMAL", value=least, seed=first["seed"])
    if undecided:
        return dict(verdict="SEARCH_LIMIT")
    return dict(verdict="PROVEN_INFEASIBLE" if all(finding(r) == "PROVEN_INFEASIBLE" for r in rows)
                else "INFEASIBLE_WITHIN_BOUND")


def truth(row):
    return "PROVEN_INFEASIBLE" if row["hopeless"] else "INFEASIBLE_WITHIN_BOUND" if row["time"] is None else WORKS


def less(seed, i):
    return tuple(n - (j == i) for j, n in enumerate(seed))


def derive(problem, rows, finding):
    prices = {tuple(r["seed"]): dict(price(problem, r["seed"]), time=r.get("time") or 0) for r in rows}
    of = {tuple(r["seed"]): finding(r) for r in rows}
    best = {m: pick(rows, finding, lambda r: prices[tuple(r["seed"])][m], m == "time") for m in MEASURES}
    fine = [tuple(r["seed"]) for r in rows if finding(r) == WORKS]
    point = {s: tuple(prices[s].values()) for s in fine}
    pareto = [list(s) for s in fine if not any(
        point[o] != point[s] and all(a <= b for a, b in zip(point[o], point[s])) for o in fine)]
    parts = lambda s: [i for i, n in enumerate(s) if n]
    irreducible = [list(s) for s in fine if all(of[less(s, i)] in NO for i in parts(s))]
    order = ["PROVEN_INFEASIBLE", "INFEASIBLE_WITHIN_BOUND", OPEN, WORKS]

    def after_loss(row):
        s = tuple(row["seed"])
        lost = [of[less(s, i)] for i in parts(s) if "machine" in problem["offer"][i]["part"]]
        return min([of[s], *lost], key=order.index)
    tolerant = pick(rows, after_loss, lambda r: prices[tuple(r["seed"])]["cost"])
    return dict(best=best, pareto=pareto, irreducible=irreducible, tolerant=tolerant)


def judge(job):
    problem, answer, limited, table = job
    out, wrong = Counter(), []
    say = lambda ok, what: ok or wrong.append(f"{problem['id']}: {what}")
    verdicts, findings = Counter(), Counter()
    exact = {tuple(r["seed"]): r for r in table["rows"]}
    say([r["seed"] for r in answer["rows"]] == [r["seed"] for r in table["rows"]], "other seeds")
    for row in answer["rows"]:
        seed, t = tuple(row["seed"]), exact[tuple(row["seed"])]
        out["seeds"] += 1
        findings[row["finding"]] += 1
        say(not (t["hopeless"] and t["time"] is not None), f"{seed} refutes its proof")
        say((row["finding"], row.get("time")) == (truth(t), t["time"]), f"{seed} {row['finding']} but {truth(t)}")
        if row["finding"] == WORKS:
            out["witnesses"] += 1
            say(run(problem, world(problem, seed), row.get("witness", [])) == row["time"], f"{seed} witness")
    mine = derive(problem, table["rows"], truth)
    for part in ("best", "pareto", "irreducible", "tolerant"):
        say(answer[part] == mine[part], part)
    # Take one part away: the old schedule must fail, and no other exists.
    witness = {tuple(r["seed"]): r.get("witness", []) for r in answer["rows"]}
    for seed in map(tuple, mine["irreducible"]):
        for i in (i for i, n in enumerate(seed) if n):
            out["removals"] += 1
            rest = less(seed, i)
            say(exact[rest]["time"] is None, f"{rest} works without a needed part")
            site = problem["spec"]["sites"]["site"]
            say(run(problem, world(problem, rest), witness[seed]) is None, f"{rest} old schedule works")
            out["removals_of_knowledge"] += "knowledge" in problem["offer"][i]["part"]
            assert site == problem["spec"]["sites"]["site"]
    # An interrupted search may know less, never something else.
    for row in limited["rows"]:
        t = exact[tuple(row["seed"])]
        findings[row["finding"]] += 1
        if row["finding"] == OPEN:
            out["interrupted"] += 1
            out["interrupted_but_feasible"] += t["time"] is not None
        else:
            say((row["finding"], row.get("time")) == (truth(t), t["time"]), f"{row['seed']} limited")
    again = derive(problem, limited["rows"], lambda r: r["finding"])
    for m, best in [*limited["best"].items(), ("tolerant", limited["tolerant"])]:
        expected = mine["tolerant"] if m == "tolerant" else mine["best"][m]
        say(best == (again["tolerant"] if m == "tolerant" else again["best"][m]), f"limited {m}")
        verdicts[best["verdict"]] += 1
        if best["verdict"] in ("PROVEN_MINIMAL", *NO):
            say(best["verdict"] == expected["verdict"] and best.get("value") == expected.get("value"), f"limited {m} wrong")
        elif best["verdict"] == "FEASIBLE":
            say(best["value"] >= expected["value"], f"limited {m} better than the optimum")
    for best in [*answer["best"].values(), answer["tolerant"]]:
        verdicts[best["verdict"]] += 1
    alternatives = len(mine["irreducible"])
    return dict(out), wrong, dict(verdicts), dict(findings), answer["best"]["cost"]["verdict"], len(mine["pareto"]), alternatives


def sign(wins, losses):
    n = wins + losses
    return sum(comb(n, k) for k in range(wins, n + 1)) / 2**n if n else 1.0


def main():
    problems, answers, limited, tables, trials = map(read, sys.argv[1:6])
    with ProcessPoolExecutor(max_workers=8) as pool:
        judged = list(pool.map(judge, zip(problems, answers, limited, tables, strict=True)))
    total, verdicts, findings, wrong = Counter(), Counter(), Counter(), []
    for out, bad, v, f, *_ in judged:
        total.update(out), verdicts.update(v), findings.update(f)
        wrong += bad
    solved = [j for j in judged if j[4] == "PROVEN_MINIMAL"]

    by_id, survived, outcomes = {p["id"]: p for p in problems}, defaultdict(lambda: ([], [])), Counter()
    for t in trials:
        p = by_id[t["problem"]]
        at = run(p, t["spec"], t["commands"])
        if (t["finding"] == "FEASIBLE") != (at is not None) or at != t["time"]:
            wrong.append(f"trial {t['problem']} {t['seed']}: {t['finding']} but {at}")
        outcomes[t["finding"]] += 1
        verdicts[t["finding"]] += t["finding"] == "UNRESOLVED"
        survived[t["problem"]][t["tolerant"]].append(at is not None)
    # Seeds without machines have nothing to lose.
    pairs = [(sum(a) / len(a), sum(b) / len(b)) for a, b in survived.values() if a and b]
    wins, losses = sum(b > a for a, b in pairs), sum(b < a for a, b in pairs)
    share = lambda i: round(sum(p[i] for p in pairs) / len(pairs), 3) if pairs else None

    seen = {k for k, n in (verdicts + findings).items() if n}
    checks = {
        "S1 at least 100 problems, every seed decided": len(problems) >= 100 and all(
            r["finding"] != OPEN for a in answers for r in a["rows"]),
        "S1-S5 nothing contradicts the independent table or the reference": not wrong,
        "S2 at least 100 witnesses": total["witnesses"] >= 100,
        "S3 at least 30 problems with a proven minimal seed": len(solved) >= 30,
        "S4 at least 100 removals": total["removals"] >= 100,
        "S5 interruptions include feasible seeds": total["interrupted_but_feasible"] >= 20,
        "S6 all eight outcomes occur": len(seen) == 8,
        "S7 no trial was cut short": outcomes["SEARCH_LIMIT"] == 0,
    }
    print(json.dumps(dict(
        schema="poie.iccr3-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks, wrong=wrong[:10],
        problems=len(problems), **total, by_cheapest_seed=Counter(j[4] for j in judged),
        verdicts=dict(sorted(verdicts.items())), findings=dict(sorted(findings.items())),
        pareto_larger_than_one=sum(j[5] > 1 for j in judged), alternative_seeds=sum(j[6] > 1 for j in judged),
        H1=dict(problems=len(pairs), wins=wins, losses=losses, p=round(sign(wins, losses), 6),
                survival_cheapest=share(0), survival_tolerant=share(1), trials=dict(outcomes)),
    ), indent=1))


if __name__ == "__main__":
    main()
