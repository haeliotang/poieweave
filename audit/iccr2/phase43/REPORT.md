# ICCR-II Phase 43 Report — Search State and Memory

Baseline `46c21169`.

- Added `iccr-exact-scale`: exact planning at 4/8/12/16 nodes with declared
  budget 100k states; outcome, cost and, on budget exhaustion, the explored
  state count are recorded in `exact_search_scale.json`.
- Memory evidence in `memory.txt` records maximum RSS for planning, exact-search
  and creation/long-run diagnostics via `/usr/bin/time -l` (process includes
  cargo launcher; not allocator-attributed).
- Unified user-network CLI and approximate-planning optimality-gap reporting
  remain NOT ESTABLISHED.
- No engine change; v53 remains chain head.
