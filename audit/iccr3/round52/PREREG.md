# ICCR-III Round 52 — Endogenous Technology in the Process Plant (Gate 6)

Registered before any scored run. Reproduce with
`audit/iccr3/reference/round52.sh DIR`; everything is computed by `score52.py`,
which reuses the statistics of `score47.py`.

## Question

Round 47 found, in the machine shop, that developing designs pays where the
floor is crowded and adds nothing significant where a shop can simply add
machines. Does that hold in the process plant of Round 51?

## Setting

`plant::evolving_plant`: the Round 51 plant with declared design axes (life,
speed, thrift; a still has no thrift, because the energy it draws ends up in
the fuel). What a design really gains is hidden, drawn per seed from -40, 0,
40, 70, 100 or 120% of the declared gain, and revealed only by research (plate,
brick, a welder, 150 energy), a prototype and a pressure test by a boiler. 600
cycles of 50 ticks, the Round 51 background disturbances, demand no strategy
can meet. Two environments: `roomy` (floor 60, reserves regrow 2 per tick) and
`crowded` (floor 40, 8 per tick).

The five strategies, the strategist and the planner are those of Round 47
(`fixed`, `expansion`, `maintenance`, `random-design`, `evolution`), with the
plant's `kit-and-spares` fleet as the common base. A plant short of energy has
no sun to add; `expansion` adds a still instead.

## What was already seen

Development used seeds 970001–970016, which are not scored. On them:

- Every strategy collapsed at first. Under unlimited demand the plant sold its
  last fuel and could not start again. Added for all strategies:
  `Policy::hold_back` (the service leaves the fuel buffer and the last quarter
  of the energy store alone; below that quarter no spare is built and no
  design developed). It is on in this tournament only.
- `expansion` filled the floor until no replacement could be built. Its room
  check now counts floor space, not machines; in the shop, where every machine
  takes one place, this is the same rule.
- Crude and ore buffers were added so that several batches run at once, and
  the crowded floor was set to 40 after 34 left no room for a prototype.

In the last development run, of 16 seeds: mean goods for fixed, expansion and
evolution were 15,794, 15,794 and 15,500 when crowded and 15,794, 15,733 and
17,015 when roomy. Evolution beat expansion on 7 seeds and lost on 9 when
crowded, 9 and 7 when roomy; it collapsed in 4 and 2 runs, fixed in none.
`expansion` hardly differs from `fixed`: in the crowded plant it has no room
by construction, and in the roomy one more machines did not raise output.

Rounds 44, 45, 46, 47, 49, 50 and 51 were re-run on this code and compared byte
for byte with their committed results before this file was committed.

**I therefore expect H1 and H2 not to replicate and H3 to hold, and add H4.**

## Scored: seeds 1–32 in both environments (320 runs)

Checks: E1 all runs reported. E2 the reference re-executes every run without
divergence. E3 every tested design was paid for. E4 at least one seed where
evolution has not collapsed, uses improved machines of generation >= 3, and
ends with lasting cumulative output above both `fixed` and `expansion`, all
development costs included.

Hypotheses, paired one-sided sign tests at 0.05, reported whichever way they
fall and not part of the verdict. H1–H3 are those of Round 47, on lifetime
output: **H1** crowded: evolution beats expansion. **H2** evolution beats
fixed in both. **H3** roomy: evolution does *not* significantly beat
expansion. New: **H4** over both environments, evolution collapses on more
seeds than fixed does (a collapse is no delivery in the last 30 cycles).

If H1 or H2 fails, the Round 47 statement that technology pays where
expansion cannot is restricted to the machine shop in `CLAIMS.md`. Nothing is
retried with other parameters.

Reported with 95% intervals as in Round 47: capacity change, energy and
reserve draw per unit sold, build time, coverage, payback, net lifetime gain
and failure rate. (`ore_drawn` counts crude and ore together here.)

## Limits known in advance

E4 selects a best case and is an existence claim only. The strategist was
written for the shop and only its one world-specific choice was adapted; a
strategist written for the plant might do better. Both worlds have one author.
Material-saving, recycling and precision designs are still not in the design
space. Federations in the plant (Gate 7) are a separate round.
