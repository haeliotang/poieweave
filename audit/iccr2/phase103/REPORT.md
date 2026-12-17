# ICCR-II Phase 103 Report — Capacity- and Energy-Coupled Exact Planning

Baseline `a850a8d8`.

- Added `solve_capacity_exact`: BFS over inventory/equipment/capability states
  with recipe equipment requirements, equipment production, capability grants
  and an optional total energy budget. Returns Optimal (minimum step count),
  Infeasible (static producer check or exhausted reachable states), or
  SearchLimit when expansions hit the caller budget.
- Tests: capacity bottleneck requires forge-tool then make-part (2 steps,
  energy 10, duration 20); removing the press producer yields Infeasible; a
  9 J budget makes the two-step plan infeasible while 10 J succeeds; expansion
  limit 1 returns SearchLimit, and adding a direct recipe makes the 1-step plan
  optimal.
- Large capacity-coupled instances, parallel occupancy scheduling and
  continuous-time energy integration remain NOT ESTABLISHED.
- No canonical engine change; v56 remains chain head.
