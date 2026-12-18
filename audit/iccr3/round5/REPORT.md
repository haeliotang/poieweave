# ICCR-III Round 5 Report — Exact Integer Planning Fail-Closed

Baseline `a872ca25`.

- The first-feasible planner uses integer run arithmetic (ceil inputs / round
  outputs) while the canonical executor uses exact f64 flows. Instead of
  emitting a plan that can under-deliver (target 1, actual 0.6), `plan_production`
  and `plan_production_authorized` now validate all recipe flows and initial
  inventory and return `PlanError::UnsupportedAmount` for non-integer values.
- `iccr-user-run` now exits 1 / reports `feasible:false` for such models
  (`single_command_user_runner_rejects_non_integer_planner_quantity`).
- Added unit test `non_integer_amount_fails_closed_instead_of_rounding`;
  `production_plan` 14 tests pass; model_cli 7 tests pass.
- Counts: ICCR 257 → 258; library 985 → 986; total 1001 → 1002.
- Still open: engine resume/lifecycle trace drop, failed occupied assets/robot
  substitution (a tentative engine fix broke 5 existing tests that rely on
  occupying a failed robot; reverted and must be redesigned with scenarios),
  hardcoded energy, temporal/expansion/poie-plan semantics.
