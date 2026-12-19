# ICCR-III Round 26 — Group Occupancy Precheck Helper

Baseline `6f8dc4b7`. Pre-registered acceptance:
- `occupancy_v2::validate_group_occupancy` validates single-step tasks without robot_alternatives before execution;
- failed occupied asset rejects the group;
- legacy engine untouched; viability lib and clippy green.
