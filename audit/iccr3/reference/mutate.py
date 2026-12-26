#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Would the differential test notice if one implementation were wrong?

Every applicable single-point semantic change is made to the reference
executor and the mutant is compared with the kernel on recorded cases.

  mutate.py list                 registered mutants, one id per line
  mutate.py run CASES_DIR        JSON verdict per mutant
"""
import ast
import copy
import json
import os
import signal
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
# Round 45 mutates the executor itself, later rounds one of its extensions.
SOURCE = (HERE / os.environ.get("POIE_REFERENCE", "kernel_ref.py")).read_text()
# Only code that defines behaviour; the auditor's own assertions are excluded.
SKIP = {"check_books", "check_lineage", "verify", "main", "canon", "digest"}
COMPARE = {ast.Lt: ast.LtE, ast.LtE: ast.Lt, ast.Gt: ast.GtE, ast.GtE: ast.Gt, ast.Eq: ast.NotEq, ast.NotEq: ast.Eq,
           ast.In: ast.NotIn, ast.NotIn: ast.In, ast.Is: ast.IsNot, ast.IsNot: ast.Is}
ARITH = {ast.Add: ast.Sub, ast.Sub: ast.Add, ast.Mult: ast.Add, ast.FloorDiv: ast.Mult}
SWAP = {"min": "max", "max": "min", "any": "all", "all": "any"}


def points(tree):
    """Yield (id, apply) for every mutation, in source order."""
    for function in ast.walk(tree):
        if not isinstance(function, ast.FunctionDef) or function.name in SKIP:
            continue
        for node in ast.walk(function):
            where = f"{function.name}:{getattr(node, 'lineno', 0)}:{getattr(node, 'col_offset', 0)}"
            if isinstance(node, ast.Compare):
                for i, op in enumerate(node.ops):
                    if type(op) in COMPARE:
                        yield f"{where}:compare{i}", lambda n=node, i=i, op=op: n.ops.__setitem__(i, COMPARE[type(op)]())
            elif isinstance(node, (ast.BinOp, ast.AugAssign)) and type(node.op) in ARITH:
                yield f"{where}:arith", lambda n=node: setattr(n, "op", ARITH[type(n.op)]())
            elif isinstance(node, ast.BoolOp):
                other = ast.Or if isinstance(node.op, ast.And) else ast.And
                yield f"{where}:bool", lambda n=node, other=other: setattr(n, "op", other())
            elif isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id in SWAP:
                yield f"{where}:swap", lambda n=node: setattr(n.func, "id", SWAP[n.func.id])
            elif isinstance(node, ast.Constant) and type(node.value) is int and node.value in (0, 1, 100, 1000):
                yield f"{where}:const", lambda n=node: setattr(n, "value", n.value + 1)
            if isinstance(node, ast.Expr) and isinstance(node.value, ast.Call):
                yield f"{where}:drop", lambda n=node: setattr(n, "value", ast.Constant(None))  # delete the statement


def registered():
    seen = {}
    for name, _ in points(ast.parse(SOURCE)):
        seen.setdefault(name, len(seen))
    return list(seen)


def build(name):
    tree = ast.parse(SOURCE)
    for candidate, change in points(tree):
        if candidate == name:
            change()
            break
    space = {"__name__": "mutant"}
    ast.fix_missing_locations(tree)
    exec(compile(tree, name, "exec"), space)
    return space


CASES = None


def load(root):
    global CASES
    CASES = [json.loads(line) for path in sorted(Path(root).glob("shard-*.jsonl")) for line in path.open()]
    CASES.sort(key=lambda c: c["seed"])


def differs(space, case):
    """Same comparison as verify_batch.check_case, for a mutant executor."""
    plant = space["Plant"](case["spec"])
    for step, attempt in enumerate(case["attempts"], 1):
        entry = attempt["entry"]
        try:
            events = plant.execute(copy.deepcopy(attempt["command"]))
        except (space["Rejected"], KeyError):
            if entry is not None:
                return f"step {step}: refuses an accepted command"
            continue
        if entry is None:
            return f"step {step}: accepts a refused command"
        if events != entry["events"]:
            return f"step {step}: events"
        if step % 10 == 0:
            plant.check_books()
    plant.check_books()
    return None if plant.export() == case["checkpoint"]["state"] else "final state"


class Hang(Exception):
    pass


def expire(*_):
    raise Hang()


def original():
    space = {"__name__": "original"}
    exec(compile(SOURCE, "kernel_ref.py", "exec"), space)
    return space


def judge(name):
    signal.signal(signal.SIGALRM, expire)
    # A mutant that cannot be built is a harness fault, never a detection.
    space = build(name)
    try:
        for case in CASES:
            signal.alarm(5)
            why = differs(space, case)
            if why:
                return name, dict(caught=True, seed=case["seed"], how=why)
        return name, dict(caught=False)
    except Exception as crash:  # crashing or hanging is as visible as diverging
        return name, dict(caught=True, seed=case["seed"], how=type(crash).__name__)
    finally:
        signal.alarm(0)


def main():
    if sys.argv[1] == "list":
        print("\n".join(registered()))
        return
    load(sys.argv[2])
    untouched = original()
    false_alarms = [c["seed"] for c in CASES if differs(untouched, c)]
    with ProcessPoolExecutor(max_workers=6, initializer=load, initargs=(sys.argv[2],)) as pool:
        results = dict(pool.map(judge, registered(), chunksize=4))
    survivors = [n for n, r in results.items() if not r["caught"]]
    print(json.dumps(dict(schema="poie.iccr3-mutants/1", cases=len(CASES), false_alarms=false_alarms, mutants=len(results),
                          caught=len(results) - len(survivors), survivors=survivors, results=results), indent=1))


if __name__ == "__main__":
    main()
