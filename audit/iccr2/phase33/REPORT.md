# ICCR-II Phase 33 Report — Random Crash Points and Durable Checkpoint

Baseline `f6653c66`.

- Test `random_crash_points_and_durable_checkpoint_restart_preserve_state`:
  - 8 seeded failure times produce checkpoints;
  - at_s equals the fault time;
  - failed robot status is recorded;
  - completed + unfinished tasks partition all group tasks;
  - checkpoint trace history equals the interrupted canonical trace;
  - canonical checkpoint bytes are produced.
- For one seed the checkpoint is atomically saved, verified against the trusted
  provenance ledger, loaded and compared field-by-field.
- Process-kill durable restart remains NOT ESTABLISHED.
- No engine change; v52 remains chain head.
