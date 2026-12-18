# ICCR-III Round 15 Report — poie-plan Joint Stock Deduction (NEGATIVE RESULT)

Baseline `b84ac8d0`.

Hypothesis: deduct gross action allocations from working lots after each goal
so joint goals cannot double-spend the same initial stock.

Result: implementation + new regression passed locally (`poie-plan` tests), but
CI "fmt, clippy, test, Base-01" failed the frozen H2c development replay:
several `A_joint`/`abl_no_replanning`/`abl_no_deadline` cases changed from
success to `blocked: missing_resource electric-energy` because the previous
planner double-counted shared stock. Updating the pre-registered H2c evidence
would invalidate a frozen experiment baseline, so the change was reverted.

No code merged; B9 poie-plan multi-goal double-spend remains OPEN and needs a
baseline migration plan (new experiment version, not silently rewriting H2c).
Counts unchanged: poie-plan 24; library 994? -> see current docs (26/993/1009).
