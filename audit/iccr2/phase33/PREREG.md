# ICCR-II Phase 33 — Random Crash Points and Durable Checkpoint Restart

Baseline `f6653c66`.

Pre-registered acceptance:

```text
seeded crash points captured as checkpoints                REQUIRED
completed/unfinished task partition is exact               REQUIRED
trace history matches interrupted canonical trace           REQUIRED
durable checkpoint file save/verify/load round-trip        REQUIRED
loaded identity/tasks equal in-memory checkpoint           REQUIRED
process-kill durable restart                               NOT YET
```

Out of scope: multi-process crash, OS-level kill semantics.
