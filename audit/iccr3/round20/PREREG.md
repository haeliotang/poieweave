# ICCR-III Round 20 — Strict Occupancy Validator (New Module; Legacy Engine Frozen)

Baseline `5c019c05`. Pre-registered acceptance:
- new module `occupancy_v2.rs` (not v57-bound) validates task occupancy: known, Available, health >= min_health, capacity >= required;
- explicit `task_resources` replacement set skips original occupied ids;
- regression added; legacy engine/survival untouched; viability lib and clippy green.
