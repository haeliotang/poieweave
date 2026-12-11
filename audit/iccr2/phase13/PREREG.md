# ICCR-II Phase 13 — Lineage/Health Persistence in Checkpoint Trace

Baseline `fa8f3585`.

Pre-registered acceptance:

```text
asset lineage recorded in execution trace                  REQUIRED
lineage rehydration from trace                              REQUIRED
health changes recorded in execution trace                  REQUIRED
health rehydration from trace                               REQUIRED
idempotent rehydration                                      REQUIRED
full crash/resume execution equivalence                     NOT YET
```

Out of scope: authorization-bound resume replay, health history ordering.
