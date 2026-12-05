# Poieweave P51 — SIGKILL Checkpoint Crash Audit

Baseline `c84a963c`.

```text
SIGKILL after atomic save -> loadable checkpoint     VERIFIED
SIGKILL before rename -> no loadable checkpoint      VERIFIED
state hash verified after recovery                   VERIFIED
power-loss hardware fault injection                  NOT ESTABLISHED
concurrent writer audit                              NOT ESTABLISHED
```

Real subprocess crash injection; no canonical semantics change.
