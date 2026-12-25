#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Judge discovered pathways, honest and forged, with both executors.

  judge.py PROBLEMS.jsonl FOUND.jsonl KERNEL_BINARY
  judge.py library PROBLEMS.jsonl        same goals with documented recipes only
"""
import copy
import json
import subprocess
import sys
import tempfile
from collections import Counter

from kernel_ref import Plant


def verdict(problem, commands):
    """None if every command is legal and the goal is met in time."""
    plant, goal = Plant(problem["spec"]), problem["goal"]
    try:
        for command in commands:
            plant.execute(command)
        plant.check_books()
    except Exception as why:
        return f"{type(why).__name__}: {why}"
    if plant.now > goal["deadline"]:
        return "too late"
    have = sum(x["qty"] for x in plant.sites[goal["site"]]["lots"].get(goal["resource"], []))
    return None if have >= goal["qty"] else f"only {have}"


def forgeries(problem, found):
    commands = found["commands"]
    yield "honest", problem, commands
    starts = [i for i, c in enumerate(commands) if c.get("start", c.get("research", {})).get("tools")]
    ghost = copy.deepcopy(commands)
    body, = ghost[starts[len(starts) // 2]].values()
    body["tools"][0] += 10**6
    yield "ghost_tool", problem, ghost
    banned = copy.deepcopy(problem)
    body, = commands[starts[-1]].values()
    banned["spec"]["sites"][body["site"]]["authorized"].remove(body["recipe"])
    yield "unauthorized_recipe", banned, commands
    late = copy.deepcopy(problem)
    late["goal"]["deadline"] = found["finished"] - 1
    yield "late", late, commands
    greedy = copy.deepcopy(problem)
    greedy["goal"]["qty"] += 100
    yield "overstated_yield", greedy, commands
    yield "unfinished", problem, commands[:-1]


def read(path):
    with open(path) as f:
        return [json.loads(line) for line in f]


def main():
    if sys.argv[1] == "library":
        for p in read(sys.argv[2]):
            for site in p["spec"]["sites"].values():
                site["authorized"] = [r for r in site["authorized"] if r in p["library"]]
            p["spec"]["links"] = []
            print(json.dumps(p, sort_keys=True))
        return
    problems = {p["id"]: p for p in read(sys.argv[1])}
    cases = [(name, d["id"], p, c) for d in read(sys.argv[2]) if d["status"] == "solved"
             for name, p, c in forgeries(problems[d["id"]], d)]
    with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as f:
        f.writelines(json.dumps(dict(problem=p, commands=c)) + "\n" for _, _, p, c in cases)
        f.flush()
        kernel = subprocess.run([sys.argv[3], "check-plans", f.name], capture_output=True, text=True, check=True).stdout.splitlines()
    assert len(kernel) == len(cases), "one verdict per plan"
    tried, wrong = Counter(), []
    for (name, ident, p, c), line in zip(cases, kernel):
        tried[name] += 1
        why = verdict(p, c)
        if (why is None, line == "accepted") != (name == "honest", name == "honest"):
            wrong.append(dict(id=ident, plan=name, reference=why, kernel=line[:120]))
    print(json.dumps(dict(schema="poie.iccr3-judgement/1", plans=dict(sorted(tried.items())), misjudged=wrong), indent=1))


if __name__ == "__main__":
    main()
