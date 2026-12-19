# ICCR-III Round 40 — Witness Replay Energy Budget Enforcement

Baseline `df924bd3`. Pre-registered acceptance:
- replay_equipment_seed rejects witness whose summed energy exceeds base.energy_budget (with 1e-9 tolerance);
- band energy budget 0.5 vs recipe energy 1.0 -> minimum_equipment_seed reports Infeasible and direct replay errors "exceeds budget".
