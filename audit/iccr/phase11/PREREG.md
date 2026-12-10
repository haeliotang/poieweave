# ICCR Phase 11 — Mutation Campaign and Counterexample Reduction

Baseline `df1b6e8a`.

Pre-registered acceptance:

```text
semantic mutation campaign with kill score              REQUIRED
detection only on semantic result change                REQUIRED
structural/executable mismatch counterexample           REQUIRED
greedy delta-debugging preserves mismatch               REQUIRED
minimizer rejects non-mismatch inputs                   REQUIRED
bounded infeasibility explicitly not a proof            REQUIRED
```

Out of scope: exhaustive mutant generation, all-faults proof, stochastic
minimizer.
