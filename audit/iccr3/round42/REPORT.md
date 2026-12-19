# ICCR-III Round 42 Report — All Feasible Corpus Seeds Executed via Canonical Engine

Baseline `f7683249`.

- Extended `tests/seed_canonical.rs` with generic `hypergraph_from_witness`
  and `run_canonical_witness`: map CapacityProblem recipes/equipment to
  Hypergraph (equipment requirements -> per-kind capability `cap-<kind>`,
  seed equipment as verified instances), then run `run_engine_with_repair_group`
  with ordered explicit tasks for witness steps.
- New test `all_feasible_corpus_seeds_execute_witness_via_canonical_engine`:
  iterates frozen 100-instance corpus; for each feasible seed (81 instances)
  canonical engine executes witness and final inventory covers targets;
  19 infeasible instances are solver/oracle-infeasible (no canonical run).
- First large-scale actual canonical execution evidence for Gate 2 seeds.
- Remaining Gate 2 gaps: infeasible instances have no canonical execution
  negative runs; full classification/Pareto/other objectives still open.
  Gate 2 NOT claimed.
- ICCR tests 279 → 280; library 1016 → 1017; total 1032 → 1033.
