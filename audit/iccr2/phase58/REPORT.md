# ICCR-II Phase 58 Report — Optimality Gap and Unresolved Ratio

Baseline `c743e291`.

- Added `approximation::measure_gap`: runs the greedy closure planner and the
  exact baseline, reporting greedy cost, exact cost, absolute/relative gap,
  exact outcome and an explicit `unresolved` flag for SearchLimit.
- Tests: chain graph gap 0; a deep-first alternative route shows greedy cost 3
  vs exact cost 1 (gap 2); budget exhaustion is reported as unresolved rather
  than zero gap.
- Large-scale exact baselines and provable approximation ratios remain NOT
  ESTABLISHED.
- No engine change; v53 remains chain head.
