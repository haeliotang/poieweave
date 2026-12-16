#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent matrix linear-invariant prover (Python, no shared Rust code).

Searches nonnegative integer weights in a bounded template family for
A^T w >= lambda w (lambda >= 1) and weighted threshold coverage.
"""
import itertools, json, sys

MAX_WEIGHT = 4

def verify(system, weights, lam):
    n = len(system["initial"])
    if len(weights) != n or len(system["matrix"]) != n or len(system["threshold"]) != n:
        return "dimension mismatch"
    if lam < 1.0:
        return "lambda below 1"
    if any(w <= 0 for w in weights):
        return "weights must be strictly positive"
    if any(entry < 0 for row in system["matrix"] for entry in row):
        return "negative matrix entry"
    for row in range(n):
        nxt = sum(system["matrix"][row][col] * system["threshold"][col] for col in range(n))
        if nxt + 1e-9 < system["threshold"][row]:
            return f"componentwise threshold closure failed at {row}"
    for i in range(n):
        transformed = sum(system["matrix"][j][i] * weights[j] for j in range(n))
        if transformed + 1e-9 < lam * weights[i]:
            return f"monotonicity failed at {i}"
    if any(system["initial"][i] < system["threshold"][i] for i in range(n)):
        return "initial below threshold"
    initial_weighted = sum(w * x for w, x in zip(weights, system["initial"]))
    required_weighted = sum(w * x for w, x in zip(weights, system["threshold"]))
    if initial_weighted + 1e-9 < required_weighted:
        return "weighted initial below required"
    return None

def prove(system):
    n = len(system["initial"])
    lam = system.get("lambda", 1.0)
    for weights in itertools.product(range(MAX_WEIGHT + 1), repeat=n):
        if any(w == 0 for w in weights):
            continue
        if verify(system, list(weights), lam) is None:
            return {"proven": True, "certificate": {"MatrixWeights": {"weights": list(weights), "lambda": lam}}}
    return {"proven": False, "reason": "no monotone weight in template family"}

def main():
    system = json.load(open(sys.argv[1], encoding="utf-8"))
    print(json.dumps(prove(system), sort_keys=True))
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
