# ICCR-II Phase 27 Report — Occupancy/Release Events

Baseline `1bc52ebf`.

- Canonical step application now records `resource_occupied` and
  `resource_released` trace events with process, participating assets, start and
  release time.
- The independent reference executor records the same occupancy intervals.
- Test `occupancy_release_events_match_independent_reference_executor` compares
  interval count, start/end timestamps, process and asset sets exactly.
- v50 frozen; v51 issued.
