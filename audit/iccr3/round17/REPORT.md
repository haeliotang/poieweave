# ICCR-III Round 17 Report — Generator Discovery Without Hardcoded IDs (E3 partial)

Baseline `2af89108`.

- E3 partial: `survival.rs` hardcoded process id `recharge-energy` and asset id
  `pv-1` in the energy interval path (both `apply_energy_interval_ledger` and
  `add_recharge`).
- Replaced with `recharge_generation(model)`: first declared process with
  positive duration, electric-energy output and non-empty `occupies`; generation
  applies only when every occupied asset is Available and health >= min_health.
- Added `recharge_uses_declared_generation_process_and_occupied_asset`:
  base08 process renamed to `solar-charge`, asset to `solar-array-9`; generation
  works; failing the array stops generation.
- Full `poie-viability --lib` 269 tests pass.
- Counts: poie-viability 364 → 365; library 994 → 995; total 1010 → 1011;
  ICCR 266; poie-plan 24.
- Still open: engine `apply_step_materials` still treats electric-energy
  *outputs* as consumption (separate E3 half); E1/E2; expansion; cert semantics.
