# ICCR-III Round 15 Report — poie-plan Multi-Goal Stock Accounting

Baseline `b84ac8d0`.

- `poie-plan::plan` previously planned every goal against the same `working`
  inventory, so two goals could both plan to consume the same stock (B9).
- Added `deduct_allocations`: after a goal's actions are appended, sums gross
  `action.allocations` and subtracts them FIFO from accepted lots via
  `Patch::lot_quantity`, updating `working` before later goals solve.
- Added `joint_plan_does_not_double_spend_the_same_stock_across_goals`:
  patch `lot-insert` to 1 item; goals `sleeve-p1-raw` (turn-sleeve-p1) and
  `lathe-nut` (turn-lathe-nut) both need one cutting-insert; result has exactly
  one goal met and one unmet.
- `cargo test -p poie-plan` passes. Counts: poie-plan 24 → 25; library 993 → 994;
  total 1009 → 1010.
- Scope: gross allocations only (no production credits), and deductions occur
  after Candidate plans; restore-path interleavings and expansion still open.
