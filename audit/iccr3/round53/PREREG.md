# ICCR-III Round 53 — Federations of Process Plants (Gate 7)

Registered before any scored run. Reproduce with
`audit/iccr3/reference/round53.sh DIR`; everything is computed by `score53.py`,
which runs the checks, hypotheses and statistics of `score48.py`.

## Question

Round 48 studied federations of machine shops. Which of its findings hold for
federations of the process plant of Round 51?

## Setting

`plant::plant_federation`: n plants on a ring, roads up to four places away,
trucks that wear out, the five organisations of Round 48 (`autarky`, `open`,
`specialist`, `isolated`, `concentrated`) with 16 machines per site, the same
federation code, member planners, shocks and loss measure. What differs:

- **No site has sunlight.** Energy is fuel. A site without crude lives on what
  others send, and what travels is the fuel itself, not a cell charged at a
  loss. In the shops energy trade was an extra; here it is a condition of life.
- Two reserves are dealt, crude and ore (12, 3, 1, 0 per group of four when
  `uneven`, 4 each when `even`). Stages: fuel, metal (plate and brick),
  machines, heat. The fuel stage sits on the richest field and metal on the
  richest deposit of the rest. Two sites get the two richer shares of each.
- Every site needs a boiler to burn fuel and a welder to mend.

`closure.py` now also counts, as a lasting source of energy, energy held in
matter that is traceable to a renewing reserve and released by a surviving
recipe. Its results for Round 48 are unchanged.

## What was already seen

Development used seeds 970001–970006 (970001–970004 with eight sites). On them:

- The metal stage was first placed without regard to ore and died at once;
  two-site worlds dealt the poorer half of the ground could not live at all.
  Both are settled by the rules above, for every organisation alike.
- Two planner deadlocks were removed, for members of a federation only:
  burning fuel is no longer put off for a boiler awaiting repair, nor for
  energy set aside for another job. Refining a carrier out of another
  (distilling) no longer counts as charging one.
- Rounds 44–47 and 49–52 were re-run on this code and are byte-identical; of
  Round 48 the first 64 runs and their closure proofs were compared, and CI
  repeats all of it.

Last development runs. Four sites, six seeds: all sites served to the end in 5
`specialist` federations, with every machine renewed once, not twice: plant
machines last longer. All `isolated` specialists had stopped. Two sites: all 6
specialist pairs lasted. Eight sites, four seeds: `open` against `autarky` 2:2
and `specialist` against `autarky` 2:2; after losing its only builder the
`concentrated` federation was dead in 4 of 4 and lost at most 7% to the loss
of another site; `specialist` lost nothing to `hub`; `open` lost more than
`specialist` to `hub` in 2 of 4; cutting the builder's roads for a tenth of
the run also killed `concentrated` in 4 of 4.

## Scored: seeds 1–32, and 1–16 with eight sites (576 runs)

Campaigns as in Round 48 without those of 16 and 32 sites: two (4
organisations), four (4), four-even (3), eight (3 organisations x 4 shocks),
eight-autarky (2 shocks). 200 cycles of 50 ticks.

Checks, as in Round 48: F1 all runs reported. F2 the reference re-executes
every run without divergence. F3 `closure.py` proves for every 2- and 4-site
specialist world that no proper subset can serve forever and does not exclude
the whole. F4 that proof reacts to the removal of each essential recipe and of
no other (`remelt`, repairs and scrapping are the inessential ones). F5 cut
off, every specialist has stopped by the last tenth, while in at least 16 of
32 joint 4-site runs all sites are served to the end with every machine of
generation **1** or later (Round 48 asked for 2; seen above). F6 heat, machines
and fuel change hands, some in atomic swaps.

Hypotheses H1–H8 are those of Round 48, word for word, paired one-sided sign
tests at 0.05, reported whichever way they fall and not part of the verdict.
My expectations from the development runs: **H5 and H6 hold; H4 fails;** H1
and H8 are open; H2, H3 and H7 were not looked at. Additionally reported, not
tested: how often `concentrated` dies of cut roads.

Where a Round 48 finding fails here it is restricted to the machine shops in
`CLAIMS.md`. Nothing is retried with other parameters.

## Not claimed

As in Round 48: no cross-host distribution or consensus, no markets or
incentives, no optimal organisation; "not excluded" is not proof of
viability. No federations of 16 or 32 plants were run. Both families of
worlds have one author and one federation code.
