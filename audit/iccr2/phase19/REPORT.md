# ICCR-II Phase 19 Report — Seeded Failure + Scarcity Closed Loop

Baseline `1d667c24`.

- Four-cycle closed loop: each cycle plans from the *actual* post-cycle inventory
  and available equipment kinds, runs the canonical native group, then carries
  `ore`/`steel` forward.
- A seeded fault (time derived from an LCG) fails the bootstrap press in cycle 0;
  the loop then removes the capability and the planner selects the manual press
  route from the scarce remaining resources.
- Test `seeded_failure_and_scarcity_trigger_closed_loop_replanning` asserts that
  post-failure cycles create a replacement press and execute production again.
- Planner bug fixed: multiple runs needed for one input resource now expand
  correctly instead of returning an unreachable resource.
- No canonical engine semantic change; v49 remains chain head.
