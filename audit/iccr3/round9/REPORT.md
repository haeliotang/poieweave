# ICCR-III Round 9 Report — Independent Review of Gate 0 Fixes

Baseline `108a7c45`. Independent reviewer report:
`audit/iccr3/round9/independent-review.md`.

Review found 4 BLOCKERs in earlier claimed fixes. Addressed this round:
- B-1 `model_graph` capability over-grant: only healthy Available assets contribute
  `provides`; unverified creation specs contribute no capability until
  commissioned; only usable assets become equipment instances.
- B-2 `exact_plan` settle off-by-one: added target now requires exact micro-unit
  coverage (no +1 tolerance). Added `settle_requires_exact_target_not_one_micro_unit_short`.
- B-3 fractional waste bypass: `validate_integer_amounts` now checks `waste`;
  fractional `inventory_override` rejected. Added `non_integer_waste_fails_closed`.
- H-2 partially addressed: kind min_health no longer max across assets; only usable
  instances are projected.

Still open (recorded in review): B-4 `temporal_replan` stale failure applied at
replan (`apply_failures`), H-1 `capacity_exact::statically_infeasible` unsound for
an irrelevant unproducible equipment recipe, plus M-level items (visiting leak,
authorization create-kind, grant not provider-bound, AlreadySatisfied executed
without engine run, dead ExactOutcome::Feasible). FINDINGS.md/NON-CLAIMS.md need
consolidation with F11–F14 and corrected test names.

Tests: exact_plan 8, production_plan 15, model_graph_alignment 1, model_cli 8,
canonical_bridge 53 passed. ICCR 260 → 262; library 988 → 990; total 1004 → 1006.
Gate 0 remains PARTIAL.
