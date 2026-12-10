# ICCR Phase 3 Report — Executable Bootstrap and Cut Analysis

Baseline `f59888c7`.

Added `executable.rs`:

- bounded BFS over integer inventory states with recipe-firing witnesses;
- `Target { capabilities, resources }`;
- fractional quantities rejected in the exact domain;
- state/depth budget exhaustion returns `SearchLimit`, never infeasible;
- equipment manufacturing/waste intentionally excluded from this exact slice.

Added `critical.rs`:

- single-point failure analysis over verified equipment instances;
- critical capability analysis by removing a capability from all equipment
  types;
- unmet target reports no cut claims (does not fabricate failure causes).

Tests: 5 executable + 3 critical. All pass.
