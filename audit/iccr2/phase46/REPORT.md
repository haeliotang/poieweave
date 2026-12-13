# ICCR-II Phase 46 Report — Exact Boundary

Baseline `03e28d0f`.

- Tests:
  - an unproducible target is `Infeasible` with adequate budget; with one state
    of budget it is correctly reported as `SearchLimit`, not infeasible;
  - the same 8-node graph is `SearchLimit` with budget 1 and `Optimal` with a
    100k budget;
  - chain optimal cost equals the node-count lower bound at 4/8/12.
- Exact optimality/infeasibility for 256/1024 nodes and joint energy-capacity
  exactness remain NOT ESTABLISHED.
- No engine change; v53 remains chain head.
