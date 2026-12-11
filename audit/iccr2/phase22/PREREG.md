# ICCR-II Phase 22 — Checkpoint/Resume Native Creation Equivalence

Baseline `ddb2eb19`.

Pre-registered acceptance:

```text
checkpoint captured during a native creation group         REQUIRED
resume authorized with bounded replan proposal             REQUIRED
resumed run completes after replacing failed robot         REQUIRED
created asset count matches uninterrupted control          REQUIRED
creation ids/lineage rehydrated identically                REQUIRED
no duplicate creation event for a native asset             REQUIRED
random crash points / durable restart                      NOT YET
```

Out of scope: process-kill crash, durable checkpoint ledger restart.
