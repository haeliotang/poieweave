# ICCR-III Round 2 Report — Gate 0 Planner/Executor Safety Fixes

Baseline `5c2df65e`.

- Fixed `iccr-user-run` false success: new output fields `target`, `target_met`;
  `executed` requires CompletedHorizon and target inventory >=1; blocked or
  target-shortfall runs exit non-zero. Added two end-to-end tests:
  wear-blocked execution (native_semantics true) and fractional target shortfall.
- Fixed `production_plan`: unverified equipment no longer grants capability;
  failed producer attempts snapshot/restore inventory/remaining/equipment/
  capabilities/steps; run budget counts repeated runs; initial equipment is
  filtered by authorization allowlist; capability producer Unauthorized/
  SearchLimit propagate; rollback on failed capability equipment attempts.
- Added five unit regressions: `unverified_equipment_does_not_grant_capability`,
  `failed_producer_attempt_is_rolled_back`, `run_budget_counts_repeated_runs`,
  `authorization_blocks_initial_equipment_capability_bypass`,
  `unauthorized_equipment_producer_is_reported_as_unauthorized`.
- ICCR tests 246 → 253, library 974 → 981, total 990 → 997.
- Still open: lossy `graph_from_model`, `exact_plan` equipment/health/order,
  temporal planner, expansion structural-only gain, `poie-plan` double-spend,
  engine resume/lifecycle/robot/energy findings. Gate 0 remains PARTIAL.
