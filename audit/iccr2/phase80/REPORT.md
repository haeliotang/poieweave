# ICCR-II Phase 80 Report — Property-Based Schedule Equivalence

Baseline `a0af445a`.

- Added deterministic seeded property tests over 4–8 task random DAGs with
  random durations and two assets: two random legal topological schedules are
  equivalent (same task set/process/duration/assets, precedence and capacity),
  while a schedule that swaps a dependent edge's timing is rejected.
- 8 seeds pass in each family; the property is over seeded generation, not an
  exhaustive proof.
- General scheduler nondeterminism and cross-version crash differential remain
  NOT ESTABLISHED.
- No engine change; v55 remains chain head.
