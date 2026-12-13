# ICCR-II Phase 48 — Resume After Process Kill

Baseline `2263c39f`.

Pre-registered acceptance:

```text
checkpoint survives SIGKILL and verifies                    REQUIRED
one-shot authorization + proposal constructed from it        REQUIRED
resume executes unfinished tasks to CompletedHorizon        REQUIRED
multi-process concurrent crash recovery                     NOT YET
```

Out of scope: concurrent multi-process crash recovery.
