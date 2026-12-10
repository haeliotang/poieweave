# ICCR Phase 11 Report — Mutation Campaign and Counterexample Reduction

Baseline `df1b6e8a`.

Added `mutation.rs`:

- deterministic semantic mutations: verified-flag flip, inventory starvation,
  recipe removal, output removal, capability removal;
- a mutation is killed only when capability set, producible-resource set or
  executable outcome changes; irrelevant edits are not counted;
- campaign kill score reported.

Counterexample reduction:

- `minimize_infeasible` reduces a **structural/executable mismatch** (Gate 0
  P3): target structurally reachable but no bounded executable witness;
- greedy removal preserves the mismatch and drops unrelated recipes;
- non-mismatch inputs are rejected;
- bounded infeasibility is explicitly not an all-depth proof.

Tests: campaign (5/5 kills), mismatch minimizer, non-mismatch rejection.
