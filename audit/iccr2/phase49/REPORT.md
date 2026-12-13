# ICCR-II Phase 49 Report — Crash-Recovery Differential

Baseline `2c11dd65`.

- The killed-child test now builds a no-kill control checkpoint in-process and
  asserts its committed state hash equals the checkpoint persisted by the
  SIGKILLed child.
- Resuming from the killed checkpoint and from the control checkpoint yields
  identical `EngineOutcome` fields (termination, survival time, full trace,
  inventory, energy ledger) and both complete the horizon.
- Cross-version crash differential and concurrent multi-process crashes remain
  NOT ESTABLISHED.
- No engine change; v53 remains chain head.
