# ICCR-II Phase 28 Report — Seeded Random Graphs and Failures

Baseline `26d30ddc`.

- Added a seeded generator producing 3–6 level production chains with randomly
  capability-gated steps.
- Test 1 (8 seeds): recursive planner -> native canonical group completes; no
  duplicate created asset ids.
- Test 2 (16 seeds): one seeded fault per run (press or robot); every run
  terminates in CompletedHorizon or Blocked, created ids remain unique and final
  inventory stays finite/non-negative.
- Failures are not forced to succeed; blocked outcomes are accepted and counted.
- No held-out suite or continuous stochastic replay is claimed.
- No engine change; v51 remains chain head.
