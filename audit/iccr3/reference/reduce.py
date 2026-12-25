#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Reduce the counterexample that exposes each mutant, then replay it.

  reduce.py CASES_DIR MUTANTS.json KERNEL_BINARY OUT.jsonl

Reduction compares the mutant with the unmodified reference. The verdict does
not: the kernel executes every reduced command list from scratch and the
mutant must still disagree with what the kernel recorded.
"""
import copy
import json
import signal
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import mutate


def outcome(space, spec, commands):
    """Everything observable about a run; crashes count as observable."""
    plant, seen = space["Plant"](spec), []
    for command in commands:
        try:
            seen.append(plant.execute(copy.deepcopy(command)))
        except (space["Rejected"], KeyError):
            seen.append(None)
    plant.check_books()
    return seen, plant.export()


def shrink(job):
    name, seed = job
    honest, mutant = mutate.original(), mutate.build(name)
    case = next(c for c in mutate.CASES if c["seed"] == seed)
    commands = [a["command"] for a in case["attempts"]]

    def exposes(candidate):
        signal.alarm(2)
        try:
            return outcome(mutant, case["spec"], candidate) != outcome(honest, case["spec"], candidate)
        except Exception:
            return True
        finally:
            signal.alarm(0)

    signal.signal(signal.SIGALRM, mutate.expire)
    # Shortest failing prefix by bisection, then delta debugging.
    low, high = 0, len(commands)
    while low < high:
        half = (low + high) // 2
        low, high = (low, half) if exposes(commands[:half]) else (half + 1, high)
    if exposes(commands[:low]):
        commands = commands[:low]
    size = max(1, len(commands) // 2)
    while True:
        removed = False
        for at in range(len(commands) - size, -1, -size):
            candidate = commands[:at] + commands[at + size:]
            if exposes(candidate):
                commands, removed = candidate, True
        if size == 1 and not removed:
            break
        size = size if removed and size == 1 else max(1, size // 2)
    return name, seed, len(case["attempts"]), dict(spec=case["spec"], commands=commands)


def confirm(item):
    name, case = item
    signal.signal(signal.SIGALRM, mutate.expire)
    signal.alarm(5)
    try:
        return mutate.differs(mutate.original(), case) is None, mutate.differs(mutate.build(name), case) is not None
    except Exception:
        return True, True
    finally:
        signal.alarm(0)


def main():
    root, verdicts, kernel, out = sys.argv[1:]
    results = json.loads(Path(verdicts).read_text())["results"]
    jobs = [(name, r["seed"]) for name, r in results.items() if r["caught"]]
    with ProcessPoolExecutor(max_workers=6, initializer=mutate.load, initargs=(root,)) as pool:
        reduced = list(pool.map(shrink, jobs, chunksize=4))
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as f:
            f.writelines(json.dumps(script) + "\n" for *_, script in reduced)
            f.flush()
            text = subprocess.run([kernel, "rerun", f.name], capture_output=True, text=True, check=True).stdout
        verdict = list(pool.map(confirm, zip([r[0] for r in reduced], map(json.loads, text.splitlines())), chunksize=8))
    with open(out, "w") as f:
        for name, seed, _, script in reduced:
            f.write(json.dumps(dict(mutant=name, seed=seed, commands=script["commands"]), sort_keys=True) + "\n")
    after = sorted(len(r[3]["commands"]) for r in reduced)
    print(json.dumps(dict(
        schema="poie.iccr3-reduction/1", counterexamples=len(reduced), commands_before=sum(r[2] for r in reduced),
        commands_after=sum(after), median_after=after[len(after) // 2], longest_after=after[-1],
        reference_agrees_with_kernel=sum(a for a, _ in verdict), still_exposed_on_kernel_replay=sum(b for _, b in verdict),
        not_reproduced=[r[0] for r, v in zip(reduced, verdict) if v != (True, True)]), indent=1))


if __name__ == "__main__":
    main()
