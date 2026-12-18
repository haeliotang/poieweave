# ICCR-III Round 8 Report — Resume State Application

Baseline `e4ced379`.

- In `resume_engine_with_authorization_event_observed`'s checkpoint branch,
  `apply_all_step_materials` was called with `&mut current` after `committed`
  had been cloned, then `current = committed` discarded those native asset
  state/lifecycle changes. It now applies to `&mut committed`, so created
  assets/lifecycle effects survive into the resumed state.
- n21r_checkpoint 69 tests and canonical_bridge 53 tests pass, including
  `native_creation_resume_matches_uninterrupted_execution`.
- E1 remains PARTIAL: resume still does not record `asset_created`/health/
  occupancy/scrapped trace entries or serialize native lifecycle state; those
  require threading the native output vectors through resume and are left open.
- No test count change (ICCR 260; library 988; total 1004).
