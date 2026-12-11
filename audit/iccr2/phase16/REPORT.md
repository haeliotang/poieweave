# ICCR-II Phase 16 Report — Planning Scale Diagnostics

Baseline `0d5c1895`.

- `bench::measure_plan_scale` plans the chain tail at 16/64/256/1024 nodes and
  records `nodes/steps/elapsed_ms/error` separately from structural closure.
- Recursive planner depth is handled on a dedicated 128 MiB stack in the
  diagnostic harness; this is a property of the recursive planner, not closure.
- Evidence: `audit/iccr2/phase16/plan_scale.json`.
- Bin: `iccr-plan-scale`.
- Native execution scale remains NOT ESTABLISHED (separate measurement needed).
