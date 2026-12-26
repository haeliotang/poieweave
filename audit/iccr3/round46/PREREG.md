# ICCR-III Round 46 — Production Pathway Discovery (Gate 5)

Registered before the planner ran on any scored goal. Reproduce with
`audit/iccr3/reference/round46.sh DIR`; thresholds are encoded in `score46.py`.

## Goals and labels

`goals.rs` draws a job-shop network (two ores, two metals, fuel, scrap, two
orders of the same operations, two parts, two frames; crafts, quantities,
energies and times random) and takes something away according to one of 12
families. It never computes an answer. Development used seeds 980001–981240 and
990100+; the scored goals are seeds 1–360 (problems sha256
`0811492ef9c78a82…`).

`LABELS.jsonl` was computed by `oracle.py` alone and is frozen here. The oracle
shares no code or method with the planner: Python, forward A* over exact stocks
with linear-programming bounds, witnesses run on the reference executor. Unlike
the planner it may read the true design gains. SOLVABLE needs a witness,
INFEASIBLE a proof under relaxations that only make things easier, the rest is
UNKNOWN. *Novel* means the documented recipes alone provably cannot do it.

Result: 198 SOLVABLE (126 of them novel), 68 INFEASIBLE, 94 UNKNOWN.

The planner's input file also carries the hidden truths, because the executor
needs them; `observe` strips them, and a test requires identical commands under
altered truths up to the first measurement. Labels are not an input.

## Criteria

- P1 labels recompute to the frozen file; >= 100 goals.
- P2 >= 30 solvable novel goals, >= 80% executed to completion by the kernel.
- P3 >= 20 infeasible goals and none claimed as solved.
- P4 every solved plan is accepted by both executors; every forgery of it (ghost
  tool, unauthorized recipe, late, overstated yield, unfinished) is refused by both.
- P5 the same planner restricted to documented recipes solves no novel goal.
- P6 every family has a solved goal, a novel one except in `documented`,
  `bottleneck` and `design`, whose obstacles are time and energy.
- P7 at least one goal reached with a synthesized design (C) and one where the
  validation experiment refuted a design and the plan was revised (D).

Reported without a threshold: search nodes and simulations, reasons for failure,
UNKNOWN goals solved, the gap to the exact energy optimum with the existing
machines (time ignored) and to a lower bound over all plans. That bound treats
new machines as nearly free and is loose.

## Classes

A documented recipes only; B a new combination of declared primitives (process,
material, component, machine, order, site, recycling, fuel); C a design chosen
within the declared design space; D a design accepted or revised on the evidence
of its own validation experiment in the model. None of this is the discovery of a
physical law. One network schema with random parameters is not every industry.
