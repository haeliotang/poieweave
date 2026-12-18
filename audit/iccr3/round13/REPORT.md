# ICCR-III Round 13 Report — Remove Dead ExactOutcome::Feasible

Baseline `3e1504a0`.

- After the round 3 BFS rewrite, `ExactOutcome::Feasible` was never constructed
  (first settled state is Optimal; budget exhaustion is SearchLimit; empty queue
  is Infeasible). Removed the variant from `exact_plan.rs`, its match arm in
  `iccr-exact-scale.rs`, and the `feasible_only` branch in `approximation.rs`.
- `exact_plan` 8 tests pass; `cargo check -p poie-iccr` clean.
- No test count change: ICCR 265; library 993; total 1009.
- Remaining review M: `grants_capabilities` provider binding. E1/E2/E3 and
  poie-plan/expansion/certificate semantics remain open.
