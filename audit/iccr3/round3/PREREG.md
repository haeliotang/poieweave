# ICCR-III Round 3 — Exact Small Planner Semantics

Baseline `4e853d33`. Pre-registered acceptance:
- `exact_plan` enforces `requires_equipment` and initial health (`health >= min_health`);
- capability creation is independent of recipe declaration order;
- existing exact-oracle/boundary/regression suites remain green.
Out of scope: full canonical planner-executor unification (graph_from_model lossy), engine resume/robot/energy fixes.
