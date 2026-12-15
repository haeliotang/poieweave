# ICCR-II Phase 82 Report — Independent Prover Cross-Generation

Baseline `fbf891f6`.

- Added `audit/iccr2/phase82/independent_prover.py`: an independent Python
  one-counter prover (repeated relaxation, negative-cycle detection, induction
  and bad-state check) that emits a JSON certificate.
- Rust test runs the Python prover, deserializes its certificate and has the
  Rust verifier accept it (`lower_bounds=[2,1]`); a draining/unsafe system is
  rejected by the Python prover and has no Rust certificate.
- An independent prover for the matrix subclass remains NOT ESTABLISHED.
- No engine change; v55 remains chain head.
