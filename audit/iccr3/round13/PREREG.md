# ICCR-III Round 13 — Remove Dead ExactOutcome::Feasible

Baseline `3e1504a0`. Pre-registered acceptance:
- remove unreachable `ExactOutcome::Feasible` variant and all match arms;
- exact_plan still returns Optimal/SearchLimit/Infeasible; tests green.
