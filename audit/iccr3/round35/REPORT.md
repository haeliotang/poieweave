# ICCR-III Round 35 Report — Seed Counterfactual Removal Test

Baseline `32dbd9f0`.

- Added `removing_each_added_seed_component_breaks_reachability`:
  found minimum seed [press] for optional press/lathe; removing press leaves
  optional lathe -> solver Infeasible; adding redundant gantry keeps [press].
- This provides counterfactual-removal evidence for the minimal seed claim on
  this small instance; still no executed canonical witness and no held-out
  corpus; Gate 2 NOT claimed.
- ICCR lib 191 tests. Counts: ICCR 272 → 273; library 1009 → 1010; total 1025 → 1026.
