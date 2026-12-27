#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 53 against audit/iccr3/round53/PREREG.md: score53.py RESULTS_DIR

The checks, hypotheses and statistics are those of Round 48 (score48.py), on
federations of process plants. Differences, all registered: no campaigns with
16 and 32 sites, 16 seeds with eight sites, and F5 asks for every machine to
have been renewed once rather than twice.
"""
import json
import sys
from pathlib import Path

from score48 import PLAN as ROUND48, score

PLAN = {name: plan for name, plan in ROUND48.items() if name not in ("sixteen", "thirty-two")}
PLAN["eight"] = (*PLAN["eight"][:4], 16)
PLAN["eight-autarky"] = (*PLAN["eight-autarky"][:4], 16)

if __name__ == "__main__":
    result = score(Path(sys.argv[1]), PLAN, generation=1)
    result["schema"] = "poie.iccr3-round53-score/1"
    print(json.dumps(result, indent=1))
