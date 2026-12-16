# ICCR-II Phase 84 Report — Independent Matrix Prover

Baseline `a3031941`.

- Added `audit/iccr2/phase84/independent_matrix_prover.py`: searches a bounded
  nonnegative integer weight template for `A^T w >= lambda w` and threshold
  coverage, emitting a `MatrixWeights` certificate.
- Rust test: Python prover finds weights for the Fibonacci exchange matrix and
  the Rust verifier accepts them; the draining matrix is rejected by Python and
  Rust returns NotProven.
- Both infinite-state subclasses now have independent Python provers whose
  certificates are accepted by Rust verifiers.
- General vector addition systems and nonlinear dynamics remain NOT ESTABLISHED.
- No engine change; v55 remains chain head.
