# ICCR-III Round 43 Report

Baseline `5f3c002d`.

- **Refuted hypothesis (kept).** Corpus case 3 needs one of `press-b` or
  `press-c`: removing `press-b` from its minimum seed leaves the problem
  feasible. Correct and now tested: a minimum seed minus any component is
  infeasible on its own, and any substitute seed is at least as large.
- **Successor kernel** `poie-evolution`: rationale and semantics in MODEL-SPEC
  v0.2. Mass balance is static per recipe and dynamic per state.
- Ten invariants, each with a detected corruption that also blocks resume; 120
  torn-write crash points with redelivery; in-flight tool loss; plans identical
  up to an unannounced future disturbance; 81/81 legacy conformance.
- **Defects found while building it.** (1) Random networks (seed 900104) showed
  a multi-slot asset could be scrapped while serving another job; an asset being
  worked on is now exclusive, in both implementations. (2) Rounding each batch
  down turned a 10% yield loss into a total loss of single-piece products;
  fractions are now carried.
- **Limits.** The kernel and its Python reference share an author and a written
  specification, so a misreading common to both would go unnoticed. The kernel
  is not covered by any certificate. Gate 1 is not claimed: see the dimension
  table for energy conversion, infrastructure, budgets and queues.
- **Packaging.** The first CI run failed because certificates v57 bind the root
  `Cargo.toml` and `Cargo.lock` by hash, so adding a workspace member made all
  41 stale. The kernel is now a workspace of its own with its own lockfile; both
  root files are byte-identical to the baseline and round 44 reproduces exactly.
