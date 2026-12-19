# ICCR-III Round 41 Report — Seed Witness Canonical Engine Bridge

Baseline `dc7537cc`.

- Added integration test `crates/poie-iccr/tests/seed_canonical.rs`
  (`seed_press_witness_enables_canonical_engine_production`):
  - minimal capacity problem (iron1 -> part1, requires press; energy1, duration1);
  - minimum_equipment_seed returns ProvenMinimal seed [press], step make-part;
  - builds the corresponding Hypergraph/Model via `model_from_graph` and runs
    `run_engine_with_repair_group` with task make-part;
  - seeded run produces part >= 1; without press the canonical run cannot
    produce part (error or <1).
- This is the first actual canonical-engine execution witness for one minimal
  seed, with a counterfactual removal check.
- Scope remains single instance; not all 100 instances have canonical witness
  bridge, no full Gate2 classification/Pareto; Gate 2 NOT claimed.
- ICCR tests 278 → 279; library 1015 → 1016; total 1031 → 1032.
