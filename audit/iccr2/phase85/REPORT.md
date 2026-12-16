# ICCR-II Phase 85 Report — Exact Plan vs Brute-Force Oracle

Baseline `d6382ead`.

- Added `exact_oracle` test: 8 seeded random small DAGs over ore→a→b→c→t with
  random alternative producers; an independent BFS over integer inventories
  computes the minimum run count, and the exact planner's Optimal cost must
  match it (Infeasible must match oracle None).
- All 8 seeds agree; this extends the exactness evidence beyond chain graphs to
  small branching production DAGs.
- Arbitrary DAGs with equipment/capability gating and larger state spaces remain
  NOT ESTABLISHED.
- No engine change; v55 remains chain head.
