#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 47 against audit/iccr3/round47/PREREG.md: score47.py RESULTS_DIR"""
import json
import math
import random
import sys
from pathlib import Path

STRATEGIES = ["fixed", "expansion", "maintenance", "random-design", "evolution"]


def interval(values):
    """Mean with a 95% bootstrap interval; the resampling seed is fixed."""
    rng = random.Random(47)
    means = sorted(sum(rng.choice(values) for _ in values) / len(values) for _ in range(2000))
    return [round(sum(values) / len(values), 3), round(means[50], 3), round(means[1949], 3)]


def rate(hits, n):
    """Share with a 95% Wilson interval."""
    z, p = 1.96, hits / n
    mid, half = (p + z * z / 2 / n) / (1 + z * z / n), z * math.sqrt(p * (1 - p) / n + z * z / 4 / n / n) / (1 + z * z / n)
    return [round(p, 3), round(max(0, mid - half), 3), round(min(1, mid + half), 3)]


def sign_test(wins, losses):
    n = wins + losses
    return sum(math.comb(n, k) for k in range(wins, n + 1)) / 2**n if n else 1.0


def payback(run, control):
    """First cycle from which cumulative output stays ahead of the control."""
    behind = [i for i, (a, b) in enumerate(zip(run["goods_by_decade"], control["goods_by_decade"])) if a <= b]
    start = behind[-1] + 1 if behind else 0
    return (start + 1) * 10 if start < len(run["goods_by_decade"]) else None


def environment(rows):
    by = {(r["strategy"], r["seed"]): r for r in rows}
    seeds = sorted({r["seed"] for r in rows})
    out = {}
    for s in STRATEGIES:
        runs = [by[s, x] for x in seeds]
        per_good = lambda key: interval([r[key] / max(1, r["goods"]) for r in runs])
        out[s] = dict(
            goods=interval([r["goods"] for r in runs]),
            capacity_change=interval([r["goods"] - by["fixed", r["seed"]]["goods"] for r in runs]),
            final_goods_per_cycle=interval([(r["goods_by_decade"][-1] - r["goods_by_decade"][-11]) / 100 for r in runs]),
            energy_per_good=per_good("energy_used"), ore_per_good=per_good("ore_drawn"),
            build_ticks=interval([r["build_ticks"] for r in runs]), coverage=interval([r["coverage"] for r in runs]),
            development_energy=interval([r["development_energy"] for r in runs]),
            designs_tested=interval([r["designs_tested"] for r in runs]),
            failure_rate=rate(sum(r["collapsed"] for r in runs), len(runs)))
    versus = {}
    for control in STRATEGIES[:-1]:
        pairs = [(by["evolution", x], by[control, x]) for x in seeds]
        wins, losses = sum(a["goods"] > b["goods"] for a, b in pairs), sum(a["goods"] < b["goods"] for a, b in pairs)
        times = sorted(t for t in (payback(a, b) for a, b in pairs) if t)
        versus[control] = dict(wins=wins, losses=losses, p=sign_test(wins, losses),
                               lifetime_gain=interval([a["goods"] - b["goods"] for a, b in pairs]),
                               paid_back=len(times), median_payback_cycle=times[len(times) // 2] if times else None)
    cases = [x for x in seeds if by["evolution", x]["improved_generation"] >= 3 and not by["evolution", x]["collapsed"]
             and by["evolution", x]["designs_tested"] and all(payback(by["evolution", x], by[c, x]) for c in ("fixed", "expansion"))]
    return dict(strategies=out, evolution_versus=versus, sustained_gain_cases=cases)


def main():
    out = Path(sys.argv[1])
    rows = {env: json.loads((out / f"{env}.json").read_text()) for env in ("crowded", "roomy")}
    checked = {env: json.loads((out / f"verify-{env}.json").read_text()) for env in rows}
    result = {env: environment(r) for env, r in rows.items()}
    advantage = {f"{env}: evolution > {c}": v["p"] < 0.05 for env, r in result.items() for c, v in r["evolution_versus"].items()}
    checks = {
        "E1 32 paired seeds, five strategies, two environments": all(
            len(r) == 160 and len({(x["strategy"], x["seed"]) for x in r}) == 160 for r in rows.values()),
        "E2 reference re-executes every run": all(c["checked"] == 160 and not c["divergent"] for c in checked.values()),
        "E3 every tested design was paid for": all(
            x["development_energy"] >= 150 * x["designs_tested"] for r in rows.values() for x in r),
        "E4 a fully costed multi-generation gain exists": any(r["sustained_gain_cases"] for r in result.values()),
    }
    hypotheses = {
        "H1 crowded: evolution > expansion": advantage["crowded: evolution > expansion"],
        "H2 both: evolution > fixed": advantage["crowded: evolution > fixed"] and advantage["roomy: evolution > fixed"],
        "H3 roomy: no advantage over expansion": not advantage["roomy: evolution > expansion"],
    }
    print(json.dumps(dict(schema="poie.iccr3-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks,
                          hypotheses=hypotheses, environments=result), indent=1))


if __name__ == "__main__":
    main()
