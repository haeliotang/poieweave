# ICCR-II Phase 60 Report — One-Counter Safety

Baseline `29ae78ba`.

- Added `one_counter`: a one-counter infinite-state subclass with control states,
  transitions carrying `Always` or `Positive` guards, and bad states defined by
  a counter threshold.
- `prove_safety` computes minimum reachable counter values via min-plus
  Bellman-Ford (negative cycles => NotProven), checks the lower bounds are an
  inductive invariant under the weakest enabled guard value, and proves bad
  states excluded only when the bound exceeds their threshold; otherwise it
  returns `NotProven` conservatively.
- Tests: safe recycling cycle proven with bounds [2,1]; draining cycle NotProven;
  reachable bad state NotProven; guarded transition checked at weakest enabled
  value (bounds [1,11,10]).
- General counter machines and general symbolic/temporal proofs remain NOT
  ESTABLISHED.
- No engine change; v53 remains chain head.
