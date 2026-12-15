#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent one-counter safety prover (Python, no shared Rust code).

Computes minimum reachable counter lower bounds by repeated relaxation,
detects reachable negative cycles, checks the inductive invariant and emits
a certificate consumable by the Rust verifier.
"""
import json, sys

def prove(system):
    states = system["states"]
    initial = system["initial_state"]
    if not (0 <= initial < states):
        return {"proven": False, "reason": "invalid initial state"}
    inf = 10**18
    dist = [inf] * states
    dist[initial] = system["initial_counter"]
    for _ in range(states):
        changed = False
        for transition in system["transitions"]:
            source = transition["from"]
            target = transition["to"]
            if dist[source] == inf:
                continue
            candidate = dist[source] + transition["delta"]
            if candidate < dist[target]:
                dist[target] = candidate
                changed = True
        if not changed:
            break
    else:
        # one more pass would still change: reachable negative cycle
        for transition in system["transitions"]:
            source = transition["from"]
            target = transition["to"]
            if dist[source] != inf and dist[target] > dist[source] + transition["delta"]:
                return {"proven": False, "reason": f"negative cycle near state {source}"}
    if any(bound < 0 for bound in dist):
        return {"proven": False, "reason": "lower bound below zero"}
    # induction check
    if dist[initial] > system["initial_counter"]:
        return {"proven": False, "reason": "initiation failed"}
    for transition in system["transitions"]:
        source = dist[transition["from"]]
        weakest = source if transition["guard"] == "Always" else max(source, 1)
        expected = weakest + transition["delta"]
        if expected < 0 or dist[transition["to"]] > expected:
            return {"proven": False, "reason": f"consecution failed on {transition['from']}->{transition['to']}"}
    for bad in system["bad"]:
        if dist[bad["state"]] < bad["threshold"]:
            return {"proven": False, "reason": f"bad state {bad['state']} not excluded"}
    return {"proven": True, "certificate": {"OneCounterLowerBounds": {"lower_bounds": dist}}}

def main():
    system = json.load(open(sys.argv[1], encoding="utf-8"))
    print(json.dumps(prove(system), sort_keys=True))
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
