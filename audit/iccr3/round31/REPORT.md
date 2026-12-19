# ICCR-III Round 31 Report — Seed Pareto Frontier Foundation

Baseline `62275869`.

- Extended `seed_search` with `SeedCandidate` and `seed_pareto_frontier`:
  enumerates optional equipment subsets (<=12), calls exact capacity solver,
  returns non-dominated candidates on (added equipment count, energy_j,
  duration_s).
- Test `seed_pareto_frontier_keeps_only_non_dominated_minimum_seed`:
  optional lathe+press yields exactly [press] with make-part witness and energy>0.
- Still small-instance foundation only: no 100-instance corpus, independent
  oracle, executable witness, redundancy/counterfactual tests; Gate 2 not claimed.
- ICCR lib 187 tests. Counts: ICCR 268 → 269; library 1005 → 1006; total 1021 → 1022.
