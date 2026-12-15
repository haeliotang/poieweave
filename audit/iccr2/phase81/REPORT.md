# ICCR-II Phase 81 Report — Automatic Recovery Within Pre-Authorized Policy

Baseline `3a1ae8db`.

- Added `automatic_robot_substitution_within_preauthorized_policy` in the n21r
  checkpoint suite: a robot-m1 failure at 9000 s blocks task B; a fixed
  pre-authorized policy scans the alternative pool, picks the first non-failed
  robot for every unfinished task (robot-m2), refreshes the choice-set
  certificate, issues a one-shot authorization and resumes to CompletedHorizon;
  robot-m1 remains Failed and task A is not rerun.
- Fully autonomous authorization and open-ended replanning remain NOT
  ESTABLISHED; recovery stays within human-preset authorization boundaries.
- No engine change; v55 remains chain head.
