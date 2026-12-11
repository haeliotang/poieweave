# ICCR-II Phase 12 Report — Native Net Expansion

Baseline `7c0e2abc`.

- Added `poie_viability::native_expansion`: metrics from `NativeEngineOutcome`
  (output, completed tasks, raw consumption, energy, created/commissioned,
  repair/scrap) and a conservative comparison verdict.
- Unit tests: equipment-only -> Zero; same-consumption extra output -> Positive;
  more-consumption extra output -> Zero; lost output -> Negative.
- Integration test runs actual canonical-native baseline and expanded groups and
  obtains Positive/Zero/Negative; expanded creates a press and produces an extra
  part with equal raw ore consumption.
- No engine semantic change; v48 remains chain head.
