# ICCR-II Phase 11 Report — State-Aware Replanning

Baseline `b8ce58c5`.

- `plan_production_from(graph, target, limit, inventory, equipment)` plans from an
  explicit current state.
- Equipment route search now tries alternatives when a candidate producer is
  cyclic/unreachable instead of failing the whole capability.
- Unit test: with no press available, planner selects `make-press-manual` and
  avoids the capability-dependent route.
- Integration test: the replanned graph executes through the canonical native
  kernel, creates the press through the manual route and produces the target
  part.
- No engine semantic change; v48 remains chain head.
