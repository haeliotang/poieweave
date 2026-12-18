# ICCR-III Round 6 Report — Temporal Failure Semantics and User Planner Projection

Baseline `22540dab`.

- `temporal_replan`: failure events now only match equipment kinds actually
  present when the event fires; a failure for an absent kind does not interrupt
  a run. Added regression `failure_of_absent_equipment_kind_does_not_interrupt`.
- `iccr-plan-check`: removed a stale private `graph_from_model` copy (it dropped
  creation/occupancy/health again) and now uses the library `model_graph`
  projection plus `available_equipment_kinds`; output now explicitly says
  `planning_only:true`, `execution_verified:false` and keeps `feasible` as
  planning feasibility. Updated model_cli assertion.
- ICCR tests 258 → 259; library 986 → 987; total 1002 → 1003.
- Still open: engine resume/lifecycle, failed occupied assets/robot substitution,
  hardcoded energy, expansion/poie-plan semantics.
