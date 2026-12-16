# ICCR-II Phase 91 Report — Capability-Gated Exact Planning

Baseline `6a06695d`.

- Extended the exact planner search state with available capabilities: recipes
  require `requires_capabilities` to be available; initial verified equipment
  grants its kind's capabilities; verified equipment creation
  (`outputs_equipment` with `verified_on_completion`) grants capabilities for
  subsequent recipes; unverified creation never grants capability.
- Test: without initial equipment, making a press (2 steel) plus stamping (1
  steel) needs 3 smelts + make + stamp = 5 runs; with a verified initial press
  the optimum drops to 2 runs; with only unverified creation the target is
  Infeasible.
- Existing chain, random-DAG oracle and gap tests still pass.
- Large gated DAGs with capacity/time coupling remain NOT ESTABLISHED.
- No canonical engine change; v55 remains chain head.
