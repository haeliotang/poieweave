# ICCR-II Phase 11 — State-Aware Replanning after Capability Loss

Baseline `b8ce58c5`.

Pre-registered acceptance:

```text
planner accepts explicit current inventory/equipment            REQUIRED
alternative route selected when capability provider is gone     REQUIRED
replanned task graph executes natively in canonical kernel      REQUIRED
new equipment created and used after replanning                 REQUIRED
SearchLimit remains distinct from infeasibility                 REQUIRED
```

Out of scope: autonomous mid-run replanning inside one engine call, authorization
revalidation, material-shortage replanning.
