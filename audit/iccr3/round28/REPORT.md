# ICCR-III Round 28 Report — Robot Alternative Usability Validation

Baseline `891c09a1`.

- E2: `occupancy_v2::validate_robot_alternatives`: for every task with
  `robot_alternatives` non-empty, at least one listed alternative must exist,
  be Available and health >= min_health; else `no_usable_robot_alternative`.
- `strict_runner` now calls both `validate_group_occupancy` and
  `validate_robot_alternatives` before delegating to legacy engine.
- Added `robot_alternative_validation_requires_a_usable_alternative`:
  ghost-robot rejected; robot-m1 accepted.
- Legacy engine unchanged; E2 PARTIAL (chosen alternative occupancy during
  execution still not enforced by legacy engine; new engine version needed).
- viability lib 274 tests; CI verifies clippy. Counts: viability 369 → 370;
  library 1003 → 1004; total 1019 → 1020.
