# ICCR-II Phase 56 — Concurrent Process Crash Recovery

Baseline `44fb0c83`.

Pre-registered acceptance:

```text
two independent child processes write checkpoints concurrently  REQUIRED
both are SIGKILLed and both checkpoints verify/load               REQUIRED
execution identities remain isolated (cross-load rejected)       REQUIRED
shared mutable state between processes                           NOT YET
```

Out of scope: concurrent writers to one execution/checkpoint.
