# ICCR-II Phase 37 Report — Irreversible Degradation

Baseline `b580ccc4`.

- Scenario: bootstrap press failed, ore stock 1. Manual press reproduction needs
  2 steel (i.e. 3 ore); the planner reports `Unreachable`.
- The canonical native group smelts the scarce ore then blocks on the stamp step:
  no replacement asset is created and no target part is produced.
- Contrast with the same failure and ore stock 4: the planner finds the manual
  press route. The outcome depends on state and resources, not on a hardcoded
  scenario branch.
- General irreversibility proofs for arbitrary models remain NOT ESTABLISHED.
- No engine change; v52 remains chain head.
