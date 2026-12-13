# ICCR-II Phase 47 — Process-Kill Durable Checkpoint

Baseline `22846272`.

Pre-registered acceptance:

```text
child process persists crash checkpoint                    REQUIRED
parent SIGKILLs child after checkpoint write               REQUIRED
parent verifies and loads checkpoint after kill            REQUIRED
checkpoint identity/status/task partition preserved        REQUIRED
full execution resume after the kill                       NOT YET
```

Out of scope: complete post-kill resume with authorization, multi-process crash.
