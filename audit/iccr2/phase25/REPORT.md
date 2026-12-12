# ICCR-II Phase 25 Report — Exact Small-Scale Planning

Baseline `26044b0a`.

- Added `exact_plan`: bounded enumeration of recipe run counts with balance checks.
- Outcomes: `Optimal`, `Feasible` (budget cut after finding a plan), `Infeasible`
  (search completed), `SearchLimit` (budget exhausted without a plan).
- Tests: optimal chain; unproducible target -> infeasible; tiny budget ->
  SearchLimit, never infeasible.
- Exactness is bounded by `max_runs` and `state_budget`; no claim for larger
  domains or continuous optimisation.
