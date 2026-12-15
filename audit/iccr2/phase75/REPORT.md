# ICCR-II Phase 75 Report — Sub-Step Health Sampling Gap

Baseline `9145840b`.

- Added `sampling_gap::WearStep`: compares the current boundary-only check
  (`health_before >= min_health`) with continuous sampling under linear wear.
- Counterexample reproduced: start 0.9, wear 0.8, min 0.2 over 10 s. The
  boundary-only check accepts the step, but health crosses 0.2 at 8.75 s; the
  continuous check rejects it.
- Safe steps (wear 0.2) and already-degraded steps agree between both checks.
- The canonical engine still checks at step boundaries only; in-engine
  continuous enforcement remains NOT ESTABLISHED.
- No engine change; v55 remains chain head.
