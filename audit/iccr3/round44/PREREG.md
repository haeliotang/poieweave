# ICCR-III Round 44 — Metabolism, Generations and Reference Agreement

Registered before any scored run. World: `worlds::machine_shop`. Reproduce with
`audit/iccr3/reference/round44.sh DIR`; thresholds are encoded in `score.py`.

## What was already seen

Development used seeds 9001–9012 and fuzz seeds 900001–900200, which are not
scored. The shock sizes, fleet and strategies were chosen on them. **The
generation suite has no random seed and its outcome was seen during
development: G1–G8 are reproducible demonstrations, not blind tests.** The
metabolism seeds 1–32 and fuzz seeds 1–1000 have not been run.

## Metabolism (Gate 3)

Strategies `lean`, `kit` (service may not consume the materials needed to
rebuild any one machine) and `kit-and-spares` (also two miners, furnaces and
gauges), each on the same 32 seeds:

- background: 1000 cycles of 50 ticks with a random disturbance every 500–3500
  ticks; state is never reset between cycles;
- eight classes, partial and total, 150 cycles each.

M1 all 32 seeds reported. M2 survival counts at 10, 100 and 1000 cycles, with at
least one run surviving 1000. M3 every class has a run still serving at the end
and one that is not. M4 every first failure has a time and a diagnosis.
**H1:** more seeds serve at the end under `kit-and-spares` than under `lean`,
paired one-sided sign test p < 0.05. If H1 fails it is reported as failed.

`PROVEN_IRRECOVERABLE` rests on a relaxation ignoring quantity, time and
capacity: no plan can serve again. `UNRESTORED_WITHIN_BOUND` proves nothing.

## Generations (Gate 4)

1400 cycles without disturbance. G1 every commissioned machine is of generation
>= 10. G2 >= 3 complete replacements and no seed asset left. G3 no missed cycle.
G4 functional equivalence. G5 degrading (precision -40 per copy), partial (gauge
cannot be rebuilt) and failing (finite ore) worlds end in proven collapse. G6 at
+20 per copy the shop performs a service that needs precision 900 while seed
machines have 850; the +0 control provably cannot. G7 destroying all makers of
generation <= n as the first n+1 build starts yields no n+1. G8 destroying
everything of generation <= n once a full n+1 fleet works leaves a shop that
serves for the rest of the run and reaches n+2. G7/G8 for n = 0..9 and, in the
improving world, n = 0..2.

## Verification (part of Gate 10)

V1 1000 random multi-site networks, 150 commands each, no invariant violation.
V2 the Python reference re-executes all 1665 runs above and all fuzz commands,
refused ones included, with no divergence in events, hash chain or final state.
