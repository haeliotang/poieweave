# ICCR Phase 10 — Executable Oracle, Properties, Mutation, Positive Expansion

Baseline `a346c44c`.

Pre-registered acceptance:

```text
independent executable BFS oracle agrees with Rust on all cases   REQUIRED
closure monotone under inventory increase                         REQUIRED
closure idempotent on saturated inventory                         REQUIRED
randomized monotonicity (20 seeded cases)                         REQUIRED
executable witness replays legally                                REQUIRED
verified-flag mutation removes capability                         REQUIRED
positive net expansion with total inventory preserved             REQUIRED
```

Out of scope: full mutation-score campaign, exhaustive graph enumeration,
counterexample minimizer, stochastic failures.
