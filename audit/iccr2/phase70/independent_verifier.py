#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent verifier for ICCR-II invariant certificates.

Re-implements the proof obligations in Python without sharing Rust code:
- one-counter lower bounds: initiation, consecution (weakest enabled guard),
  non-negativity, bad-state exclusion;
- matrix weights: non-negativity, non-vacuity, lambda >= 1, monotonicity
  (A^T w >= lambda w), threshold and weighted initial bound.
"""
import json, sys

def verify_one_counter(data, cert):
    bounds = cert.get("lower_bounds")
    if bounds is None:
        payload = cert.get("OneCounterLowerBounds")
        if isinstance(payload, dict):
            bounds = payload.get("lower_bounds")
    if not isinstance(bounds, list):
        return "wrong certificate kind or missing lower_bounds"
    states = data["states"]
    if len(bounds) != states:
        return "lower_bound length mismatch"
    if bounds[data["initial_state"]] > data["initial_counter"]:
        return "initiation failed"
    for transition in data["transitions"]:
        source = bounds[transition["from"]]
        guard = transition["guard"]
        weakest = source if guard == "Always" else max(source, 1)
        expected = weakest + transition["delta"]
        if expected < 0:
            return "transition drives counter negative"
        if bounds[transition["to"]] > expected:
            return "consecution failed"
    for bad in data["bad"]:
        if bounds[bad["state"]] < bad["threshold"]:
            return f"bad state {bad['state']} not excluded"
    return None

def verify_matrix(data, cert):
    payload = cert.get("MatrixWeights")
    if not isinstance(payload, dict):
        return "wrong certificate kind"
    weights = payload["weights"]
    lam = payload["lambda"]
    n = len(data["initial"])
    if len(weights) != n or len(data["matrix"]) != n or len(data["threshold"]) != n:
        return "dimension mismatch"
    if lam < 1.0:
        return "lambda below 1"
    if any(w <= 0 for w in weights):
        return "weights must be strictly positive"
    if any(entry < 0 for row in data["matrix"] for entry in row):
        return "negative matrix entry"
    for row in range(n):
        nxt = sum(data["matrix"][row][col] * data["threshold"][col] for col in range(n))
        if nxt + 1e-9 < data["threshold"][row]:
            return f"componentwise threshold closure failed at {row}"
    for i in range(n):
        transformed = sum(data["matrix"][j][i] * weights[j] for j in range(n))
        if transformed + 1e-9 < lam * weights[i]:
            return f"monotonicity failed at {i}"
    if any(data["initial"][i] < data["threshold"][i] for i in range(n)):
        return "initial below threshold"
    initial_weighted = sum(w * x for w, x in zip(weights, data["initial"]))
    required_weighted = sum(w * x for w, x in zip(weights, data["threshold"]))
    if initial_weighted + 1e-9 < required_weighted:
        return "weighted initial below required"
    return None

def main():
    obj = json.load(open(sys.argv[1], encoding="utf-8"))
    kind = obj["kind"]
    if kind == "one_counter":
        error = verify_one_counter(obj["system"], obj["certificate"])
    elif kind == "matrix":
        error = verify_matrix(obj["system"], obj["certificate"])
    else:
        error = f"unknown system kind {kind}"
    if error:
        print(json.dumps({"verified": False, "error": error}))
        return 1
    print(json.dumps({"verified": True}))
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
