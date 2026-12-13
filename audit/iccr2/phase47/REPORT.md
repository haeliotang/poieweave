# ICCR-II Phase 47 Report — Process-Kill Durable Checkpoint

Baseline `22846272`.

- Added `iccr-checkpoint-child`, which runs a two-task group with a robot fault,
  persists the crash checkpoint and then sleeps.
- Test `killed_process_checkpoint_is_durably_loadable` spawns the child, waits
  for the checkpoint file, SIGKILLs the child, then verifies the trusted
  checkpoint file and loads it twice; execution identity, checkpoint time,
  failed robot status and the two-task partition are preserved and both loads
  share the same commitment hash.
- Full post-kill execution resume under authorization and multi-process crash
  recovery remain NOT ESTABLISHED.
- No engine change; v53 remains chain head.
