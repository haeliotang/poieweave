# ICCR-II Phase 35 Report — External Dependencies and Future Potential

Baseline `f0fa2c12`.

- Added `ecosystem_metrics`:
  - `planned_external_dependencies`: resources consumed by planned steps with no
    planned producer and no initial stock;
  - `compare_external_dependencies`: removed/added dependencies between baseline
    and expanded plans;
  - `self_reproduction_potential`: equipment kinds whose production recipe is
    enabled by capabilities they themselves provide (plus available equipment),
    closed over newly available capabilities.
- Tests: expansion removes an external catalyst dependency; a press that can
  produce itself is detected; an expansion adds a new self-reproducing press2.
- General economic valuation of future potential remains NOT ESTABLISHED.
- No engine change; v52 remains chain head.
