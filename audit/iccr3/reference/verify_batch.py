#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Check many worlds in parallel against the independent reference executor.

  verify_batch.py runs DIR   every DIR/<id>/{spec,checkpoint}.json + journal.jsonl
  verify_batch.py fuzz DIR   every line of DIR/shard-*.jsonl, refusals included
"""
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from carrier_ref import Plant, Rejected, digest, verify


def check_run(path):
    spec = json.loads((path / "spec.json").read_text())
    entries = [json.loads(line) for line in (path / "journal.jsonl").read_text().splitlines()]
    try:
        return path.name, None, verify(spec, entries, json.loads((path / "checkpoint.json").read_text()))
    except Exception as problem:  # any crash of the reference is a divergence too
        return path.name, f"{type(problem).__name__}: {problem}", None


def check_case(case):
    plant, refused = Plant(case["spec"]), 0
    for step, attempt in enumerate(case["attempts"], 1):
        entry = attempt["entry"]
        before = digest(plant.export()) if entry is None else None
        try:
            events = plant.execute(attempt["command"])
        except (Rejected, KeyError) as reason:
            if entry is not None:
                return f"step {step}: only the kernel accepts ({reason!r})"
            if digest(plant.export()) != before:
                return f"step {step}: refusal had an effect"
            refused += 1
            continue
        if entry is None:
            return f"step {step}: only the reference accepts {attempt['command']}"
        if events != entry["events"]:
            return f"step {step}: events diverge"
        plant.check_books()
    if plant.export() != case["checkpoint"]["state"]:
        return "final state diverges"
    return None


def check_shard(path):
    out = []
    with open(path) as f:
        for line in f:
            case = json.loads(line)
            try:
                problem = check_case(case)
            except Exception as crash:
                problem = f"{type(crash).__name__}: {crash}"
            out.append((f"seed {case['seed']}", problem, None))
    return out


def main():
    mode, root = sys.argv[1], Path(sys.argv[2])
    with ProcessPoolExecutor(max_workers=6) as pool:
        if mode == "runs":
            results = list(pool.map(check_run, sorted(p.parent for p in root.glob("*/spec.json")), chunksize=4))
        else:
            results = [r for shard in pool.map(check_shard, sorted(root.glob("shard-*.jsonl"))) for r in shard]
    bad = [(name, problem) for name, problem, _ in results if problem]
    detail = {name: info for name, problem, info in results if info}
    summary = dict(verdict="AGREE" if results and not bad else "DIVERGE", checked=len(results), divergent=len(bad),
                   examples=bad[:5], entries=sum(i["entries"] for i in detail.values()))
    if len(sys.argv) > 3:
        Path(sys.argv[3]).write_text(json.dumps({n: i["state_sha256"] for n, i in sorted(detail.items())}, indent=1) + "\n")
    print(json.dumps(summary, indent=1))
    sys.exit(0 if summary["verdict"] == "AGREE" else 1)


if __name__ == "__main__":
    main()
