# ICCR-II Gate 3 — Recursive Production Planning (first slice)

Status: PARTIAL. The ICCR closure planner now derives a recursive resource and
equipment plan, and that plan executes through the canonical native kernel.

## Implemented

- `plan_production(graph, target_resources, max_steps) -> Vec<PlannedStep>`:
  - recursively satisfies recipe inputs and capability/equipment requirements;
  - selects equipment producers recursively (equipment participates in its own
    reproduction);
  - returns post-order firing steps with run counts;
  - `Unreachable`, `Cycle` and `SearchLimit` are distinct outcomes.
- Recipe `verified_on_completion` now creates an `Available` asset with provider
  registration at the canonical step transaction (manufacture+commissioning
  fused only when the recipe explicitly declares it).
- Integration test `recursive_planner_drives_native_canonical_execution`:
  planner output -> explicit group tasks -> canonical native execution creates
  the required press and produces the target part.

## Not implemented

```text
exact optimal plan / feasibility proofs                NOT ESTABLISHED
joint material+energy+capacity planner                 NOT ESTABLISHED
dynamic replanning after failure/material shortage     NOT ESTABLISHED
authorization-bounded plan validation                  NOT ESTABLISHED
three-generation lineage experiment                    NOT ESTABLISHED
```
