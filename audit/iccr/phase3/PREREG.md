# ICCR Phase 3 — Executable Bootstrap and Single-Point Failure Analysis

Baseline `f59888c7` (Gate 2 oracle slice).

Pre-registered acceptance:

```text
quantity-insufficient bootstrap correctly rejected       REQUIRED
multi-firing serial witness                              REQUIRED
deadlock cycle has no executable witness                 REQUIRED
state-budget exhaustion is not infeasibility             REQUIRED
fractional quantity rejected in exact integer domain     REQUIRED
redundant equipment is not a single-point failure        REQUIRED
single equipment / capability is critical                REQUIRED
```

Out of scope: equipment manufacturing inside the exact BFS, waste streams,
time/capacity scheduling, fractional exact search, random/mutation oracle.
