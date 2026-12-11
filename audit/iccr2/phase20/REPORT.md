# ICCR-II Phase 20 Report — Finite-State Sustainable Region

Baseline `70e7fead`.

- Added `finite_sustainability`: a bounded abstraction
  `(ore, steel, parts, presses, health)` with smelt/make/stamp/recycle/repair
  transitions and declared caps.
- Sustainable region = greatest fixpoint of states from which an infinite
  transition sequence remains inside the abstraction (deadlock-free forever).
- Tests:
  - fully depleted state is not in the region;
  - a reachable sustainable closed-loop state exists;
  - a greedy synthesized policy stays inside the region for 64 steps;
  - bounded state count is explicit.
- Finite abstraction uses a recycling assumption of 2 ore per part; this is a
  model parameter, not a physical claim.
- Claim is explicitly bounded: no unbounded or infinite-state proof.
- No canonical engine change; v49 remains chain head.
