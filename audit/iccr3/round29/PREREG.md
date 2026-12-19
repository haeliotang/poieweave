# ICCR-III Round 29 — iccr-user-run Uses Strict Runner

Baseline `65d17e99`. Pre-registered acceptance:
- `iccr-user-run` invokes `strict_runner::run_engine_with_repair_group_native_strict`;
- strict occupancy/alternative prechecks apply to user-facing CLI;
- all model_cli tests green; legacy engine untouched.
