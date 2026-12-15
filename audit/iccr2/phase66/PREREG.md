# ICCR-II Phase 66 — Concurrent Shared-State Writer Exclusion

Baseline `8a6d1770`.

Pre-registered acceptance:

```text
two simulated writers race on one site lease                 REQUIRED
exactly one writer holds the lease                           REQUIRED
loser commit rejected                                        REQUIRED
acquisition race finding recorded and fixed                  REQUIRED
distributed consensus / multi-host consensus                 NOT YET
```

Out of scope: consensus protocols, crash-stale lease recovery policy.
