# ICCR-III Round 47 — Endogenous Technology (Gate 6)

Registered before any scored run. Reproduce with
`audit/iccr3/reference/round47.sh DIR`; everything is computed by `score47.py`.

## Setting

`worlds::evolving_shop`: the round 44 shop plus declared design axes (life,
speed, thrift, solar output). What a design really gains is hidden, drawn per
seed from -40, 0, 40, 70, 100 or 120% of the declared gain, and revealed only by
research, a prototype and a test, whose material, energy and machine time the
kernel charges. 600 cycles of 50 ticks, random disturbances, demand no strategy
can meet. Two environments: `roomy` (floor space 40, ore regrows 2 per tick) and
`crowded` (space 22, ore 8 per tick).

Within a seed all strategies share the initial state, hidden gains and
disturbances, and one planner:

1. `fixed` keeps its fleet and its technology.
2. `expansion` adds a machine at the bottleneck every 20 healthy cycles.
3. `maintenance` keeps more spares, repairs and renews earlier.
4. `random-design` develops random designs and adopts whatever passes the test.
5. `evolution` expands exactly like 2 and also develops the design its own
   journal and measurements suggest, adopting it only if measured better.

So evolution against expansion isolates what technology adds.

## What was already seen

Development used seeds 970001–970016. On them several planner defects were found
and repaired **for all strategies**: one batch per material at a time, machines
never idle enough to be repaired, a repair deadlock, output taking precedence
over survival, producing modules for their scrap, and a rebuild reserve that
ignored design parts. These repairs raised expansion far more than evolution.
The `crowded` environment was added after seeing that ore, which no design
saves much of, limits roomy shops. In the last development run mean goods for
expansion and evolution were 36,824 and 39,371 (roomy), 35,053 and 36,477
(crowded), with 4 and 6 collapses of 16 when crowded.

## Scored: seeds 1–32 in both environments (320 runs)

Checks: E1 all runs reported. E2 the reference re-executes every run without
divergence. E3 every tested design was paid for. E4 at least one seed where
evolution has not collapsed, uses improved machines of generation >= 3, and ends
with lasting cumulative output above both `fixed` and `expansion`, all
development costs included.

Hypotheses, paired one-sided sign tests on lifetime output at 0.05, reported
whichever way they fall and not part of the verdict: **H1** crowded: evolution
beats expansion. **H2** evolution beats fixed in both. **H3** roomy: evolution
does *not* significantly beat expansion.

Reported with 95% intervals: capacity change, energy and ore per good (ore is
the external dependency), build time, coverage, payback, net lifetime gain and
failure rate. A failure is no delivery in the last 30 cycles.

E4 selects a best case and is an existence claim only. H1–H3 carry the
comparison. Material-saving, recycling and precision designs are not in the
declared design space.
