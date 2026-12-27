# ICCR-III Round 50 — Minimum industrial seeds (Gate 2)

Registered before any scored run. Reproduce with
`audit/iccr3/reference/round50.sh DIR`; thresholds are encoded in `score50.py`.

## Question

A bare site has ore, sunlight, space and common knowledge, but no machines.
Which machines, metal, energy and know-how must be brought so that it can start
up, and what is the least of each? Rounds 30–43 answered this for a legacy
corpus without time, wear or built machines. Here every candidate is decided on
the successor kernel, with machine wear and ageing, space, power, infrastructure
and budgets. Definitions are in MODEL-SPEC, "Seeds".

`seeds::problem(seed)` draws a workshop: 5 materials, 4 machine kinds that can
also be built there, 13 recipes, 5–6 components on offer, a deadline of 5–9
ticks, and a goal: a product, a machine built on the spot, or both. The
generator does not know whether a goal can be met.

## Two exact solvers

- `seeds.rs` tries every schedule tick by tick on the kernel itself, breadth
  first, for *every* combination on offer. It never infers one seed from
  another: more can be worse, since machines take up space. It skips only jobs
  whose product would come too late to contribute to the goal.
- `seed_oracle.py` runs no kernel. It has its own page of dynamics, decides only
  at moments when something new has become possible, and searches best first
  under a critical-path bound, without a limit.

## Scored: problems 1–200

- **S1** Every seed of every problem is decided within 2,000,000 states, and
  both solvers agree on each finding and each earliest time. Seeds proven
  hopeless by the relaxation are searched by the oracle all the same.
- **S2** Every working seed has a schedule that the reference executor runs to
  the goal at exactly the claimed tick (at least 100).
- **S3** For equipment, mass, energy, cost, number of dependencies and time,
  verdict, optimum and seed equal those derived again from the oracle's table;
  so do the Pareto set over all six, the irreducible seeds (alternative ways to
  begin) and the cheapest seed that tolerates the loss of any one machine on
  delivery. At least 30 problems have a proven minimal seed.
- **S4** From every irreducible seed each part is removed in turn (at least 100
  removals): the old schedule fails on the reference executor and the oracle
  finds no other.
- **S5** The same search stopped after 200 states: whatever it still claims is
  true, and an undecided seed is never called infeasible. At least 20 of the
  undecided seeds do work.
- **S6** All eight outcomes named in the goal occur.
- **S7** Accidents: the cheapest seed and the cheapest tolerant one each lose
  each of their kinds of machine once, unannounced, at the same random fraction
  of their fastest start-up. The planner notices only when it happens and plans
  again. The reference confirms every outcome; no trial hits the limit.

**H1** (one-sided sign test over problems, 0.05, reported whichever way it falls
and not part of the verdict): tolerant seeds survive a larger share of these
accidents. Tolerance is only defined for losses on delivery, and the deadline
stays the same.

## What was already seen

Development used problems 990001–990060 and 991001–991200. The two solvers never
disagreed about a seed both had decided. Three changes were made because the
kernel search did not finish on every seed: one shift at a time in the mine,
shorter jobs and deadlines, and the rule about jobs that come too late; with
that rule all 1,756 working seeds of the second set kept their earliest times.
On that set, of 200 problems 104 had a proven minimal seed, 89 failed within the
bound and 7 were proven infeasible; tolerant seeds survived 76% of accidents
against 45%, better in 13 problems and worse in none.

Gate 2 will be claimed if S1–S7 hold, for problems of this size.

## Not claimed

Nothing about large seeds: combinations and schedules are enumerated. One grade
of material, one site, no designs and no random yield; the solver refuses other
worlds. Both solvers have the same author.
