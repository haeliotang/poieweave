# ICCR-III Round 56 — What Sustains the Shop and the Plant (Gate 8)

Registered before any run of `round56.sh` on the registered worlds. Reproduce
with `audit/iccr3/reference/round56.sh DIR`. Definitions and theorems:
`DEFINITIONS.md`. Everything is deterministic.

## Question

For the machine shop and the process plant, with every machine life, the heat
of the fuel (plant) and the share of good pieces (shop) scaled: where can some
schedule serve for ever, where can none, and do the two kinds of certificate
ever contradict each other?

## Worlds

- `shop`: 17 lives (5 to 90 per cent) x 10 shares of good pieces (25 to 100
  per cent), 170 worlds.
- `plant`: the same lives x 12 heats of fuel (12 to 90 per cent), 204 worlds.
- `lean`: the bench of Round 54, 12 lives (3 to 14) x 7 energies per dig (1 to
  8), 84 worlds, every schedule enumerated.
- The 144 grid worlds and 7 cases of Round 54, whose exact verdicts are known.
- 2,000 rough benches (seeds 910000 to 911999) in random play, 1,000 ticks
  each.

Each world of the planes gets a bound and at most eight attempts of the
scheduler (rounds of 1,000 or 2,000 ticks; repairs below 20, 30, 10 or 0 per
cent), 400 rounds each, refuted worlds included.

## What was already seen

The method was built on a coarser scan of both planes at other points: lives
4, 6, 8, 9, 10, 15, 20, 22, 25, 30, 35, 40, 45, 50, 70, 100; heat 5 to 100;
good pieces 10 to 100 in tens. There the plant was refuted at every life up to
heat 20 and sustained at life 100 from heat 40; the shop was refuted at every
life up to 30 per cent good pieces, and sustained from life 35 without waste
and at life 100 with 80 and 90 per cent. Three of the
registered points were among those run: the shop at life 5 and 9 without
waste (refuted; open) and at life 9 with 90 per cent (open). No plant point
was. Of `lean`, three worlds were run: l03-e8 and l08-e2 and l14-e5, all
unsustainable. Bounds for Round 54's grid and cases were computed. Rough play
was run on seeds 0 to 39, 900000 to 900399 and 9910000 to 9911999. The hypotheses are
therefore informed interpolations, except H6.

## Scored: all must hold for PASS

- **S1** every world has a bound, and the implementation that did not compute
  it proves it and its attainment.
- **S2** every bound lowered by one per cent, every allowance lowered by one
  piece and every certificate with a negative multiplier is refused.
- **S3** a certificate of zero from a refuted world is refused for every
  sustained world it is offered to.
- **S4** both implementations replay every lasso for 3 laps with one proof.
- **S5** no world has both an accepted refutation and an accepted lasso.
- **S6** no lasso has a lap rate above its world's bound.
- **S7** where all schedules were enumerated, a bound of zero never meets a
  sustainable world, nor an allowance below the most any schedule exports.
- **S8** the reference rebuilds all 84 graphs of `lean` and agrees.
- **S9** no real run, random or along a lasso (20,000 ticks), breaks a row.
- **S10** rows that forget the last use (s_k = 0) are broken by real runs.
- **S11** along every lasso three twins with more of every countable stock
  stay alike for 2,000 ticks; one with poor units of every stock does not.
- **S12** the two cycles that lose a fraction are refused by both and stop.
- **S13** an `exact` label on a cycle that leaves poorer ore is refused.

## Hypotheses: reported either way, not needed for PASS

- **H1** in every column all refuted lives lie below all sustained ones.
- **H2** plant: at heat 23 per cent or less every scanned life is refuted.
- **H3** plant: at heat 47 per cent or more some scanned life is sustained.
- **H4** shop: at 35 per cent good pieces or less every scanned life is
  refuted.
- **H5** shop: at 85 per cent or more some scanned life is sustained.
- **H6** `lean`: at life 14 a dig of 1 unit is sustainable, one of 8 is not.
- **H7** `lean`: some unsustainable world has a positive bound, some a zero.
- **H8** `deep`, which Round 54 could only run until it stopped, is refuted.

## What the result will be used for

If all of S1 to S13 hold, every criterion of Gate 8 has been met for the
worlds named here, and its status becomes PASS **with the scope stated**, as
for Gates 1 and 2: one author, designed worlds, one site, no disturbances,
lemmas argued and tested. If any fails it stays PARTIAL. No declared boundary
changes in either case; GENERAL INFINITE-STATE SUSTAINABILITY stays NOT
ESTABLISHED.

## Limits

Both implementations are by one author. The planes scale all lives together.
What lies between the two frontiers is unknown, and the width of that band is
reported.
