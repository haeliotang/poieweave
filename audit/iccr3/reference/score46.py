#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Score Round 46 against audit/iccr3/round46/PREREG.md: score46.py RESULTS_DIR

  score46.py labels ORACLE.jsonl     strip witnesses, for the frozen labels
"""
import json
import sys
from collections import Counter
from pathlib import Path

FROZEN = Path(__file__).resolve().parents[1] / "round46/LABELS.jsonl"
KEYS = ("id", "label", "why", "novel", "energy_bound", "energy_as_is", "equipment")


def read(path):
    with open(path) as f:
        return [json.loads(line) for line in f]


def spread(values):
    values = sorted(values)
    pick = lambda q: round(values[int((len(values) - 1) * q)], 3)
    return dict(n=len(values), median=pick(0.5), p90=pick(0.9), worst=pick(1)) if values else dict(n=0)


def main():
    if sys.argv[1] == "labels":
        for row in read(sys.argv[2]):
            print(json.dumps({k: row[k] for k in KEYS}, sort_keys=True))
        return
    out = Path(sys.argv[1])
    labels, found = read(out / "labels.jsonl"), {d["id"]: d for d in read(out / "found.jsonl")}
    library = {d["id"]: d for d in read(out / "library.jsonl")}
    judged = json.loads((out / "judgement.json").read_text())
    family = {d: found[d]["family"] for d in found}
    solved = {i for i, d in found.items() if d["status"] == "solved"}
    novel = [r["id"] for r in labels if r["label"] == "SOLVABLE" and r["novel"]]
    hopeless = [r["id"] for r in labels if r["label"] == "INFEASIBLE"]
    unknown = [r["id"] for r in labels if r["label"] == "UNKNOWN"]
    rate = sum(i in solved for i in novel) / max(1, len(novel))
    classes = Counter(found[i]["class"] for i in solved)
    families = {f: dict(goals=sum(family[i] == f for i in family), solved=sum(family[i] == f for i in solved),
                        solved_novel=sum(family[i] == f for i in solved if next(r for r in labels if r["id"] == i)["novel"]))
                for f in sorted(set(family.values()))}
    by_id = {r["id"]: r for r in labels}
    own = [i for i in solved if by_id[i]["energy_as_is"] and not any(
        "build" in c.get("start", {}).get("recipe", "") for c in found[i]["commands"])]
    checks = {
        "P1 labels as frozen": labels == read(FROZEN) and len(labels) == len(found) >= 100,
        "P2 at least 30 solvable novel goals": len(novel) >= 30,
        "P2 at least 80% of them solved": rate >= 0.8,
        "P3 at least 20 infeasible goals": len(hopeless) >= 20,
        "P3 no infeasible goal claimed": not solved & set(hopeless),
        "P4 honest plans accepted, forged refused": judged["plans"]["honest"] == len(solved) and not judged["misjudged"],
        "P5 documented recipes solve no novel goal": not any(library[r["id"]]["status"] == "solved" for r in labels if r["novel"]),
        "P6 every family solved, novel in all but documented": all(
            v["solved_novel"] or f in ("documented", "bottleneck", "design") and v["solved"] for f, v in families.items()),
        "P7 synthesized and revised designs executed": classes["C"] >= 1 and classes["D"] >= 1,
    }
    print(json.dumps(dict(
        schema="poie.iccr3-score/1", verdict="PASS" if all(checks.values()) else "FAIL", checks=checks, goals=len(labels),
        labels=Counter(r["label"] for r in labels), solved=len(solved), novel_solvable=len(novel), novel_solved_rate=round(rate, 4),
        unknown_solved=len(solved & set(unknown)), library_solved=sum(d["status"] == "solved" for d in library.values()),
        classes=dict(sorted(classes.items())), families=families,
        unsolved=dict(sorted(Counter(f"{by_id[i]['label']}/{found[i]['status']}" for i in found if i not in solved).items())),
        main_obstacle_of_unsolved=dict(sorted(Counter(
            max(found[i]["effort"]["obstacles"], key=found[i]["effort"]["obstacles"].get, default="none")
            for i in found if i not in solved).items())),
        nodes_when_solved=spread([found[i]["effort"]["nodes"] for i in solved]),
        simulations_when_solved=spread([found[i]["effort"]["simulations"] for i in solved]),
        gap_to_exact_optimum_with_existing_machines=spread([found[i]["energy"] / by_id[i]["energy_as_is"] - 1 for i in own]),
        gap_to_lower_bound=spread([found[i]["energy"] / by_id[i]["energy_bound"] - 1 for i in solved if by_id[i]["energy_bound"]]),
    ), indent=1))


if __name__ == "__main__":
    main()
