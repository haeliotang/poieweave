# ICCR-II Phase 38 Report — Creation-Heavy and Long-Run Scale

Baseline `6529eed7`.

- Added `poie-native-scale-extra` with two diagnostic classes:
  - creation-heavy: 16/64/128 native asset creations through the canonical step
    transaction;
  - long-run: 16/64/128 four-step evolution cycles (64/256/512 tasks).
- Evidence in `audit/iccr2/phase38/extra_scale.json`: all runs complete, runtime
  and created counts are reported per class.
- Creation and long-run measurements are separate from planning/closure metrics.
- Memory profiling and 1024-node creation-heavy campaigns remain NOT
  ESTABLISHED.
- No engine change; v52 remains chain head.
