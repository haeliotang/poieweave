# ICCR-III Round 18 — Opt-In poie-plan Stock Accounting (Legacy Baseline Preserved)

Baseline `ec1a7950`. Pre-registered acceptance:
- `plan()` keeps legacy behavior for frozen H2c baseline replay;
- new `plan_with_stock_accounting()` deducts gross allocations after each goal;
- regression verifies two consuming goals on one cutting-insert yield 1 met + 1 unmet;
- all poie-plan suites and H2c replay semantics stay green.
