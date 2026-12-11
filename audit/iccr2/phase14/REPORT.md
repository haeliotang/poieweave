# ICCR-II Phase 14 Report — Three-Generation Recovery

Baseline `25bcb94a`.

- Scenario: one smelt step wears the bootstrap press below failure, a native
  repair step restores it, then three `make-press` steps reproduce generations.
- Test `three_generation_run_recovers_from_bootstrap_failure` asserts:
  repair lifecycle event; three created presses; lineage
  bootstrap -> gen1 -> gen2 -> gen3; final `CompletedHorizon`.
- No engine semantic change; v49 remains chain head.
