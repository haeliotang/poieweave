# ICCR-II Phase 97 Report — Continuous-Time Replanning Loop

Baseline `334976d8`.

- Added `temporal_replan::run_temporal_plan`: executes planned steps run-by-run
  against a failure timeline; an equipment failure inside a run interrupts that
  run, removes the failed equipment kind, and (when replanning is enabled)
  recomputes the plan from current inventory and remaining equipment.
- Test: target 2 parts with press-a failing at 25 s. Without replanning the
  timeline stops at 25 s with one part (target_output 0.5). With replanning the
  loop smelts one more steel, builds press-b, stamps the second part and
  completes after the interruption (1 interruption, 1 replan, elapsed > 25 s).
  A zero replan budget stops incomplete.
- Full integration of continuous-time replanning into the canonical engine
  (mid-step interruption/repair coupling) remains NOT ESTABLISHED.
- No canonical engine change; v56 remains chain head.
