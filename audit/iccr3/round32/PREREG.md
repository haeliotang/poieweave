# ICCR-III Round 32 — Minimum Initial Resource Seed Search

Baseline `a6453991`. Pre-registered acceptance:
- new `minimum_resource_seed(base, resource, max_amount, max_expansions)` searches minimum absolute initial amount of one resource;
- returns Feasible with required_amount + steps; Infeasible or SearchLimit distinct;
- regression: 2 iron needed for 2-iron recipe; bound 1 Infeasible.
