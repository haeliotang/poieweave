# ICCR Phase 1 Report — Gate 1 + Gate 2 initial slice

Baseline `f59ab59c`.

Implemented `crates/poie-iccr`:

- `model.rs`: typed resources, equipment types/instances with health and
  verified flags, recipes with multiple inputs/outputs, equipment outputs,
  capabilities, required equipment, duration, energy, waste, validation.
- `closure.rs`: least-fixed-point structural closure with blocked-why evidence,
  greedy executable inventory closure (feasible witness, not optimizer),
  external dependency candidates.
- `docs/iccr/GATE0-FORMAL-MODEL.md`: definitions D1–D8 and propositions
  P1–P6 separating structural reachability, executable feasibility and
  sustainability.

Tests (7): AND/OR closure, deadlock cycle, equipment capability gate,
co-products/waste, unverified manufactured equipment, negative quantity
rejection, external dependency candidate.

Open: exact/Pareto bootstrap search, timed capacity, engine integration,
independent oracle, scale gradient, sustainability proof, net expansion.

Certificate impact: adding the crate changes `Cargo.lock`, which is in the
canonical `RUNTIME` hash set. v36 certificates were frozen at
`audit/iccr/phase1/historical/v36-certificate-hashes.json` and 41 v37
successors were issued; v37 historical/active verifiers and tamper controls
pass.
