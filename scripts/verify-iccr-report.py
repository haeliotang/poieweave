#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Verify one ICCR certificate against its case file bytes."""
import json, sys

def fnv1a64(data):
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h

case_path, report_path = sys.argv[1], sys.argv[2]
data = open(case_path, "rb").read()
report = json.load(open(report_path, "r", encoding="utf-8"))
problems = []
if report.get("schema") != "poie.iccr-report/1": problems.append("schema")
if report.get("spec_version") != "iccr-model/1": problems.append("spec version")
if report.get("graph_fnv1a64") != format(fnv1a64(data), "016x"): problems.append("graph hash")
for key in ("closure", "bootstrap", "reproduction", "sustainability"):
    if key not in report: problems.append(f"missing {key}")
if problems:
    print("ICCR certificate FAIL: " + ", ".join(problems), file=sys.stderr)
    raise SystemExit(1)
print(f"ok ICCR certificate: {report['graph_fnv1a64']}")
