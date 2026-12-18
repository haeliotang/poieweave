# ICCR-III Round 10 Report — Close B-4 and H-1

Baseline `e4dd4da3`.

- B-4 `temporal_replan`: failure events are now consumed in the time interval
  since the last check (`failures_applied_through`). A stale event at 15s for
  press-b is not re-applied after a replan creates press-b at >25s. Added
  `stale_failure_before_replan_does_not_remove_new_equipment` (replan enabled,
  completes, target_output 1.0).
- H-1 `capacity_exact::statically_infeasible`: removed the equipment-loop static
  rejection; irrelevant recipes with unproducible equipment no longer make a
  solvable problem Infeasible. BFS enforces requirements only when fired. Added
  `irrelevant_recipe_with_unproducible_equipment_does_not_make_problem_infeasible`.
- Tests: capacity_exact 7, temporal_replan 4 passed. ICCR 262 → 264; library
  990 → 992; total 1006 → 1008.
- Remaining review items: M-level visiting leak, authorization create-kind,
  grant not provider-bound, AlreadySatisfied without engine run, dead Feasible;
  FINDINGS/NON-CLAIMS consolidation.
