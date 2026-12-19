# ICCR-III Round 36 — ProvenMinimal vs Feasible Seed Classification

Baseline `6715f7f3`. Pre-registered acceptance:
- minimum_equipment_seed/minimum_resource_seed return ProvenMinimal only when all smaller candidates were exhausted without SearchLimit;
- if a smaller candidate hit SearchLimit before a feasible seed is found, status is Feasible (minimality not proven);
- max_expansions=0 yields SearchLimit, not Infeasible.
