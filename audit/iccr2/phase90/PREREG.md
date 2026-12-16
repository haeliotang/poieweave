# ICCR-II Phase 90 — Cross-Version Crash Differential (v12 Envelope vs Full v1 Snapshot)

Baseline `0419d177`.

Pre-registered acceptance:

```text
same crash point exported as v12 envelope and full v1     REQUIRED
full v1 reload produces identical hash/at/tasks/statuses  REQUIRED
resume continuation from both formats agrees              REQUIRED
two different historical engine binaries                  NOT YET
```

Out of scope: old compiled engine binaries, on-disk format upgrades.
