# ICCR-II Phase 90 Report — Cross-Version Crash Differential

Baseline `0419d177`.

- Added `cross_version_crash_differential_v12_vs_full_v1_snapshot` in the n21r
  suite: the same robot-failure crash checkpoint is represented as the v12
  RepairCheckpoint envelope and as the full v1 checkpoint snapshot.
- The full v1 snapshot reloads with identical commitment hash, at_s, completed/
  unfinished tasks and asset statuses. Resuming from either representation with
  a one-shot authorization yields identical termination (CompletedHorizon),
  survived_s and final energy inventory.
- A differential across two historical compiled engine binaries remains NOT
  ESTABLISHED.
- No engine change; v55 remains chain head.
