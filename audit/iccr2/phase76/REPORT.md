# ICCR-II Phase 76 Report — Resolution of Sub-Step Sampling Counterexample

Baseline `06e2e613`.

- Declared the canonical wear contract: wear is applied atomically at step
  completion (`WearSemantics::AtomicAtCompletion`), so health is constant during
  the step and the start-of-step check covers the execution interval.
- The phase-75 linear-in-step counterexample is retained as an out-of-contract
  model: `boundary_check_sound` is true for atomic wear and false for linear
  in-step wear (crossing at 8.75 s).
- This resolves the counterexample by refining theory/contract, not by changing
  engine semantics; linear in-step health sampling remains NOT ESTABLISHED.
- No engine change; v55 remains chain head.
