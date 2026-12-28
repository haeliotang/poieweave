#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 52 against audit/iccr3/round52/PREREG.md: score52.py RESULTS_DIR

The checks and statistics are those of Round 47 (score47.py), applied to the
process plant. H1-H3 are the Round 47 hypotheses; H4 is new.
"""
import json
import sys
from pathlib import Path

from score47 import environment, sign_test

RESEARCH_ENERGY = 150


def main():
    out = Path(sys.argv[1])
    rows = {env: json.loads((out / f"{env}.json").read_text()) for env in ("crowded", "roomy")}
    checked = {env: json.loads((out / f"verify-{env}.json").read_text()) for env in rows}
    result = {env: environment(r) for env, r in rows.items()}
    advantage = {f"{env}: evolution > {c}": v["p"] < 0.05 for env, r in result.items() for c, v in r["evolution_versus"].items()}
    checks = {
        "E1 32 paired seeds, five strategies, two environments": all(
            len(r) == 160 and len({(x["strategy"], x["seed"]) for x in r}) == 160
            and {x["seed"] for x in r} == set(range(1, 33)) for r in rows.values()),
        "E2 reference re-executes every run": all(c["checked"] == 160 and not c["divergent"] for c in checked.values()),
        "E3 every tested design was paid for": all(
            x["development_energy"] >= RESEARCH_ENERGY * x["designs_tested"] for r in rows.values() for x in r),
        "E4 a fully costed multi-generation gain exists": any(r["sustained_gain_cases"] for r in result.values()),
    }
    # H4: over both environments, does developing designs cost survival?
    by = {(env, x["strategy"], x["seed"]): x for env, r in rows.items() for x in r}
    pairs = [(by[env, "evolution", s], by[env, "fixed", s]) for env in rows for s in range(1, 33)]
    lost, saved = sum(a["collapsed"] and not b["collapsed"] for a, b in pairs), sum(b["collapsed"] and not a["collapsed"] for a, b in pairs)
    p4 = sign_test(lost, saved)
    hypotheses = {
        "H1 crowded: evolution > expansion": advantage["crowded: evolution > expansion"],
        "H2 both: evolution > fixed": advantage["crowded: evolution > fixed"] and advantage["roomy: evolution > fixed"],
        "H3 roomy: no advantage over expansion": not advantage["roomy: evolution > expansion"],
        "H4 evolution collapses more often than fixed": p4 < 0.05,
    }
    print(json.dumps(dict(schema="poie.iccr3-round52-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks,
                          hypotheses=hypotheses, collapse_evolution_only=lost, collapse_fixed_only=saved, h4_one_sided_p=p4,
                          environments=result), indent=1))


if __name__ == "__main__":
    main()
