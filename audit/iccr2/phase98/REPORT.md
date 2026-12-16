# ICCR-II Phase 98 Report — Affine Offset Invariants and Soundness Correction

Baseline `e7430e67`.

- Added `AffineRecyclingSystem` (`x' = A x + b`): a template weight with
  strictly positive weights, `A^T w >= lambda w`, `w·b >= 0` yields
  `w·x_{t+1} >= lambda w·x_t + w·b`; a 32-step simulation keeps the weighted
  bound.
- **Soundness correction found during this work**: the earlier matrix prover
  accepted partial weights and checked only `w·initial >= w·threshold`, which
  does not imply every counter meets its own threshold (e.g. identity matrix
  with a negative drain on one counter could still be "proven" via a weight on
  another counter). Fixed by requiring strictly positive weights and
  coordinate-wise closure `A*threshold (+b) >= threshold` in the Rust prover,
  Rust certificate verifier, Python verifier and Python matrix prover;
  affected matrix tests (Fibonacci, draining matrix, independent prover and
  verifier) still pass.
- Negative-offset drain and insufficient-initial-threshold cases are rejected.
- General nonlinear or stochastic systems remain NOT ESTABLISHED.
- No canonical engine change; v56 remains chain head.
