# ICCR Phase 16 Report — Seeded Stochastic Failure Ecosystem

Baseline `6369bce5`.

Added `classify_with_failures`:

- deterministic seeded LCG failure injection after each production cycle;
- failures mark equipment unverified/zero-health, never create capability;
- the following cycle's explicit recovery policy may replace equipment through
  verified-equipment recipes;
- trajectory classification: `Stable` at zero failure probability,
  `Recovering` when replacements occur, `Degenerate`/`Collapse` otherwise.

Test `stochastic_failures_are_seeded_and_recoverable` covers both zero and full
failure probability.
