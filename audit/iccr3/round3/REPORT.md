# ICCR-III Round 3 Report — Exact Small Planner Semantics

Baseline `4e853d33`.

- Replaced the fixed-order run-count DFS in `exact_plan` with breadth-first
  state-space search over fixed-point (1e-6) inventory, equipment counts,
  capabilities and per-recipe run counts. First settled state is minimum-run
  optimal; state budget exhaustion reports SearchLimit; exhausted queue reports
  Infeasible.
- Initial equipment only contributes capability/equipment if `verified` and
  `health >= min_health`; `requires_equipment` is checked; unverified creation
  contributes no capability; recipe order no longer changes feasibility.
- Added three regressions: `requires_equipment_is_enforced`,
  `degraded_initial_equipment_does_not_grant_capability`,
  `capability_creation_is_independent_of_recipe_declaration_order`.
- Existing exact_plan unit tests (4), exact_oracle (8 random seeds vs independent
  brute force) and exact_boundary tests pass; full `cargo test -p poie-iccr`
  passes. ICCR tests 253 → 256; library 981 → 984; total 997 → 1000.
- Still open: lossy graph_from_model, iccr-plan-check execution, temporal/expansion
  semantics, poie-plan multi-goal allocation, engine resume/lifecycle/robot/energy.
