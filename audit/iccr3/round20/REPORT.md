# ICCR-III Round 20 Report — Strict Occupancy Validator (New Module)

Baseline `5c019c05`.

- Added `crates/poie-viability/src/occupancy_v2.rs` (`pub mod occupancy_v2;`)
  with `validate_task_occupancy(model, process, task_resources)`:
  - every occupied id used by the firing must exist, be Available, have
    health >= min_health, and capacity >= process capacity requirement;
  - occupied ids outside an explicit `task_resources` set are treated as
    replaced by a chosen alternative (robot substitution).
- Legacy `engine.rs` untouched (v57 binds its hash); E2 remains PARTIAL until a
  new engine version calls this validator and conformance baselines are migrated.
- Added `strict_occupancy_rejects_failed_occupied_asset_and_allows_explicit_alternative`:
  failed lathe-1 rejected; explicit `{gauge-1}` replacement allowed.
- viability lib 269 tests; clippy clean. Counts: viability 365 → 366;
  library 996 → 997; total 1012 → 1013. ICCR 266, poie-plan 25.
