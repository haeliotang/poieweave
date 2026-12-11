# ICCR-II Phase 4 — Step-Boundary Capability Enforcement and Native Use

Baseline `b727b769`.

Pre-registered acceptance:

```text
step transaction rejects missing required capability        REQUIRED
rejection occurs in canonical state machine, not planner    REQUIRED
newly commissioned asset serves a later native task         REQUIRED
commissioned provider registration authorises that task     REQUIRED
all execution entry points share step enforcement           REQUIRED (apply_all/apply_due covered)
task-start enforcement                                      NOT YET
capacity/health/quality/authorization enforcement           NOT YET
```

Out of scope: scheduler re-planning on capability loss, revocation semantics.
