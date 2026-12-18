# ICCR-III Round 19 Report — Opt-In Generalized Energy Generator

Baseline `ef1ed2ad`.

- Round 17 generalized generator directly changed legacy energy conformance.
- This round preserves legacy `apply_energy_interval_ledger` (and
  `apply_energy_interval`) exactly (hardcoded pv-1/recharge-energy), and adds
  opt-in `apply_energy_interval_ledger_general` using `recharge_generation`:
  first declared process with positive duration, electric-energy output and
  non-empty occupies, usable only when all occupied assets are Available and
  health >= min_health.
- Legacy `add_recharge` unchanged.
- Added `opt_in_general_generator_uses_declared_process_and_occupied_asset`:
  base08 renamed to `solar-charge`/`solar-array-9`; generation works; failing
  the array stops generation.
- viability lib 269 tests pass; clippy clean. Counts: viability 364 → 365;
  library 995 → 996; total 1011 → 1012. ICCR 266, poie-plan 25.
- E3 remains PARTIAL: new opt-in API; default/legacy paths and step-material
  energy-output handling still open, migration to new model version pending.
