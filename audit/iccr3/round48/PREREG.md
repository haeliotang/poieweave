# ICCR-III Round 48 — Federations of Industrial Sites (Gate 7)

Registered before any scored run. Reproduce with
`audit/iccr3/reference/round48.sh DIR`; everything is computed by `score48.py`.

## Setting

`worlds::federation`: n sites on a ring, roads up to four places away with delay
and haulage energy, trucks that wear out. Every site has its own ore, sunlight,
machines, energy store, know-how (authorized recipes), planner and authority. In
an `uneven` world each group of four sites is dealt ore 12, 3, 1, 0 and energy
inflow 160, 120, 90, 30 per tick; in an `even` one everybody gets 4 and 100.

A member's planner sees its own site and what linked neighbours tell it: the
unit cost at which they would supply something, and their orders. It decides
alone what to make, buy, build, repair, ship and refuse. Deliveries owed in both
directions leave as one atomic command. Energy travels in cells charged at a
loss. Members are cooperative: no prices are paid, nobody cheats, and quotes
between neighbours arrive at once. All of it is one process with one journal.

Organisations share endowments, stocks and 16 machines per site:

- `autarky`: everybody knows everything; no roads.
- `open`: the same with roads.
- `specialist`: one stage per site (metal, parts, machines, goods); two for n = 2.
- `isolated`: the specialists without roads.
- `concentrated`: only one site can build machines, with a double fleet; the
  other would-be builders only consume.

Runs last 200 cycles (100 for 16 and 32 sites) of 50 ticks with random
disturbances at every site. Halfway, `hub` destroys all machines and stocks of
one machine builder, `other` those of a random site of another stage, and
`roads` cuts all roads of the builder for a tenth of the run. The same site is
struck in every organisation of a seed.

## What was already seen

Development used seeds 970001–970006. The first planners traded far worse than
autarky; circular reselling, one-batch ore stocks, sites filled with dead
machines and trucks built last were repaired for all organisations. The last
development runs showed: open about 25% above autarky when uneven and level when
even; one-stage specialists at or below autarky; the federation dead after
losing its only builder in 6 of 6 seeds; with two builders in 1 of 6; next to no
loss when merely trading. The division of labour that emerges in `open` is small
(about 0.05 against 0.62 for imposed specialists). A rehearsal of the whole
pipeline on seeds 970001–970004 passed F1–F6.

## Scored: seeds 1–32 (1–8 for 16 and 32 sites), 848 runs

Checks: F1 all runs reported. F2 the reference re-executes every run without
divergence. F3 `closure.py` proves for every 2- and 4-site specialist world that
no proper subset of sites can serve forever, whatever the plan, and does not
exclude the whole. F4 that proof reacts to the removal of each essential recipe
and of no other. F5 cut off, every specialist has stopped by the last tenth of
the run, while in at least 16 of 32 joint 4-site runs all sites are served to
the end with every machine at least of generation 2. F6 goods, machines and
energy cells change hands, some in atomic swaps.

Hypotheses, paired one-sided sign tests at 0.05, reported whichever way they
fall and not part of the verdict:

- **H1** 8 sites, uneven: `open` out-produces `autarky`.
- **H2** 4 sites: the ratio open/autarky is larger when uneven than when even.
- **H3** 4 sites, open: division of labour (mean Krugman distance of the sites'
  stage mix) is larger when uneven than when even, with identical know-how.
- **H4** `hub`: the other sites lose more when specialised than when trading.
- **H5** cascade, concentrated: the others lose more to `hub` than to `other`.
- **H6** `hub`: concentrated loses more than specialist.
- **H7** `roads`: specialists lose more than traders while the roads are cut.
- **H8** specialists out-produce autarky. *Predicted to fail.*

A loss is one minus goods consumed after the shock over the undisturbed twin's.

## Not claimed

No cross-host distribution or consensus, no markets or incentives, no optimal
organisation. "Not excluded" by the closure proof is not proof of viability.
