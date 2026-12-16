# ICCR-II Phase 95 — Mid-Run Event Timeline Audit

Baseline `f0069d8b`.

Pre-registered acceptance:

```text
task may not start on degraded/failed used asset                REQUIRED
task may not start when used resource quality is mismatched     REQUIRED
task spanning asset failure must be marked aborted              REQUIRED
event ordering / invalid task windows rejected                  REQUIRED
automatic engine mid-run event processing                       NOT YET
```

Out of scope: engine live quality/health event execution.
