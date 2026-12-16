# ICCR-II Phase 87 Report — Allocator-Level Attribution

Baseline `22257750`.

- Added `allocator_attribution` test with a counting `GlobalAlloc` wrapper over
  `System`; one canonical native creation run (make-press) is measured:
  42,698 bytes allocated, 34,550 bytes deallocated, 436 allocations in this run
  (local observation; assertions only require non-zero tracked activity and one
  created asset).
- Whole-process peak attribution, leak analysis and allocator tuning remain NOT
  ESTABLISHED.
- No engine change; v55 remains chain head.
