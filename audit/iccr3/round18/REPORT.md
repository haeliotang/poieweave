# ICCR-III Round 18 Report — Opt-In poie-plan Stock Accounting

Baseline `ec1a7950`.

- Round 15 failed because directly changing `plan()` changed frozen H2c dev
  replay outputs. This round preserves legacy `plan()` (calls
  `plan_with_mode(false)`) and adds `plan_with_stock_accounting()` which runs
  `plan_with_mode(true)`.
- In stock-accounting mode, after a goal's actions are appended, gross
  `allocations` are deducted FIFO from working accepted lots before later goals
  solve. Legacy mode does not deduct, so H2c golden replay is unchanged.
- Added `opt_in_stock_accounting_prevents_joint_goal_double_spend`:
  lot-insert=1 item; goals sleeve-p1-raw and lathe-nut both need one cutting-insert;
  opt-in returns exactly 1 met + 1 unmet.
- `cargo test -p poie-plan` passes; clippy clean. Counts: poie-plan 24 → 25;
  library 994 → 995; total 1010 → 1011. ICCR 266, viability 364.
- Gate 0 B9 remains PARTIAL: new API is safe option; default/H2c migration still
  needs a versioned new experiment (old baseline preserved).
