# ICCR-III Round 27 Report — Strict Runner Wrapper

Baseline `41382ec3`.

- Added `crates/poie-viability/src/strict_runner.rs`
  (`run_engine_with_repair_group_native_strict`): pre-validates group occupancy
  with `occupancy_v2::validate_group_occupancy`, then delegates to legacy
  `run_engine_with_repair_group_native`; error format string preserves reason.
- Added `strict_runner_rejects_failed_occupied_asset_before_engine`: base08
  lathe-1 Failed; strict wrapper returns occupied_asset_unavailable without
  reaching legacy runner.
- Legacy API unchanged (v57 hashes intact). E2 partially closed for new callers
  with no-alternative single-step tasks; alternative tasks/new engine version
  remain open.
- viability lib 273 tests; clippy clean. Counts: viability 368 → 369; library
  1002 → 1003; total 1018 → 1019.
