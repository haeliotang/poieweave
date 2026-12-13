# ICCR-II Phase 42 — Legal Trace Equivalence for Scheduling

Baseline `bc9ad238`.

Pre-registered acceptance:

```text
explicit equivalence relation for schedule reordering     REQUIRED
task identity/process/duration/assets must agree          REQUIRED
precedence violation => not equivalent                    REQUIRED
per-asset capacity overlap => not equivalent              REQUIRED
general scheduler nondeterminism completeness             NOT YET
```

Out of scope: probabilistic scheduler equivalence, complete nondeterminism.
