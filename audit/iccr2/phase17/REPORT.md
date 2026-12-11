# ICCR-II Phase 17 Report — Native Execution Scale

Baseline `28146735`.

- Added `poie-native-scale` bin: builds a chain of native processes requiring an
  available capability, runs them through the canonical engine as explicit tasks,
  and records completion/runtime per size.
- Evidence `audit/iccr2/phase17/native_scale.json`:

```text
16   nodes: 3.2 ms
64   nodes: 10.0 ms
256  nodes: 107 ms
1024 nodes: 1629 ms
all CompletedHorizon
```

- This is native execution measurement, separate from structural closure and
  planning diagnostics.
- Creation-heavy native scale and memory profiling remain NOT ESTABLISHED.
