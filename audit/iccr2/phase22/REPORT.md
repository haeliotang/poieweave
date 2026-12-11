# ICCR-II Phase 22 Report — Checkpoint/Resume Native Creation

Baseline `ddb2eb19`.

- Scenario: explicit native group with two smelt steps, a native press creation,
  and a stamping step; robot-m1 fails mid-group, producing a checkpoint.
- A bounded replan proposal reassigns unfinished tasks to robot-m2 and a
  checkpoint-bound one-shot authorization is issued.
- Resume completes the group; rehydrated created assets (count, ids, lineage)
  match the uninterrupted control run that experiences the same failure.
- Test `native_creation_resume_matches_uninterrupted_execution`.
- No canonical engine semantic change; v49 remains chain head.
