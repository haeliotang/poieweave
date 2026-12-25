# ICCR-III Round 43 — Corrected Seed Counterfactuals and Successor Kernel

Baseline `5f3c002d`. Acceptance:

- the uncommitted hypothesis "removing any component of a minimum seed makes the
  problem infeasible" is tested on the frozen corpus and corrected if false;
- a versioned successor kernel implements MODEL-SPEC v0.2 with the ten mandatory
  invariants, each with a negative control that is detected and blocks resume;
- at least 100 crash points recover without repeating or losing a command;
- final inventories equal the legacy engine on all 81 feasible corpus witnesses;
- no legacy engine, certificate or golden changes.
