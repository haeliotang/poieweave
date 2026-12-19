# ICCR-III Round 29 Report — iccr-user-run Uses Strict Runner

Baseline `65d17e99`.

- `iccr-user-run` now calls
  `poie_viability::strict_runner::run_engine_with_repair_group_native_strict`
  instead of the legacy runner directly, so the CLI applies group occupancy and
  robot-alternative usability prechecks before execution.
- Legacy engine still unchanged (v57 hash); old conformance baselines untouched.
- model_cli 8 tests pass. No test count change (ICCR 267; viability 370;
  library 1004; total 1020).
- E2 still PARTIAL: runtime occupancy of chosen alternatives still governed by
  legacy engine semantics; new engine version needed.
