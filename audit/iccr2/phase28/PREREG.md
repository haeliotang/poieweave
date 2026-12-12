# ICCR-II Phase 28 — Seeded Random Production Graphs with Failures

Baseline `26d30ddc`.

Pre-registered acceptance:

```text
seeded generator builds varied multi-level graphs           REQUIRED
planner succeeds on generated feasible graphs              REQUIRED
canonical native execution completes without faults        REQUIRED
seeded faults never violate uniqueness/inventory invariants REQUIRED
failures may complete or block; no panics                  REQUIRED
held-out suite and continuous stochastic replay            NOT YET
```

Out of scope: adversarial graph search, probabilistic reliability claims.
