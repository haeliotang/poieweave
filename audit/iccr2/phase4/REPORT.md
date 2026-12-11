# ICCR-II Phase 4 Report — Step-Boundary Capability Enforcement

Baseline `b727b769`.

- Added `enforce_step_capabilities`: every required capability must have an
  `Available` provider at the canonical step transaction. The check runs inside
  both step-material paths (main loop and resume replay), not in planner or
  preflight.
- Replaced the old negative divergence test: a graph with no provider now
  terminates `Blocked("capability_missing: ...")` instead of completing.
- Added `newly_commissioned_asset_serves_a_later_native_task`: a created asset is
  commissioned and a later task requiring its capability executes successfully
  in the same run, with the product materialised.
- v42 frozen; v43 successors issued (41).

## Honest limitations

- Capacity, health, quality and authorization are not yet part of the step
  check.
- Task-start enforcement and cancellation/replanning on capability loss are not
  implemented.
- Occupancy scheduling cannot yet choose a newly created asset; only capability
  enforcement can admit it.
