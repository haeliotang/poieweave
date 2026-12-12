# ICCR-II Phase 36 — Held-Out Semantic Mutant Suite

Baseline `6cc3b77b`.

The held-out mutation list is fixed in [heldout-mutants.json](heldout-mutants.json)
before the test is evaluated. Acceptance:

```text
all pre-registered mutants detected by snapshot comparison     REQUIRED
each failure names the mutated field                           REQUIRED
clean baseline has zero mismatches                             REQUIRED
no mutation is silently ignored                                REQUIRED
mutation score over broader suites                             NOT YET
```

Out of scope: automatic mutant generation, mutation-score threshold.
