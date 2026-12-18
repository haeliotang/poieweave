# ICCR-III Round 6 — Temporal Failure Semantics and User Planner Projection

Baseline `22540dab`. Pre-registered acceptance:
- a failure scheduled for an equipment kind not present at that time must not interrupt a run;
- `iccr-plan-check` must use the library canonical projection (no local stale copy) and explicitly declare planning-only (`execution_verified:false`);
- tests green.
Out of scope: engine resume/lifecycle and failed-occupied-asset redesign.
