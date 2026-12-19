# ICCR-III Round 26 Report — Group Occupancy Precheck Helper

Baseline `6f8dc4b7`.

- Added `occupancy_v2::validate_group_occupancy(model, group)`: pre-execution
  validation for single-step tasks with empty robot_alternatives; calls strict
  `validate_task_occupancy`. Tasks with alternatives/steps deferred to scheduler.
- Added `group_validation_rejects_task_occupying_failed_asset`: base08 process
  with failed lathe-1 is rejected by group validation.
- Legacy engine unchanged; E2 remains PARTIAL until new engine version calls it.
- viability lib 272 tests; clippy? CI verifies. Counts: viability 367 → 368;
  library 1001 → 1002; total 1017 → 1018.
