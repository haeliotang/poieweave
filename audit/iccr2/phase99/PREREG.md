# ICCR-II Phase 99 — Allocator Peak and Bounded Live Growth

Baseline `d777ae03`.

Pre-registered acceptance:

```text
track current/peak allocator bytes for a canonical run        REQUIRED
five repeated runs keep live-byte growth bounded              REQUIRED
whole-process / multithreaded leak attribution                NOT YET
```

Out of scope: whole-process leak detector, jemalloc profiling.
