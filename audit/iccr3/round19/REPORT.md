# ICCR-III Round 19 Report — Opt-In Generalized Energy Generator (New Module)

Baseline `ef1ed2ad`.

- First attempt modified `survival.rs` directly; CI showed v57 certificates stale
  because v57 binds `survival.rs` hash, plus conformance changes. Reverted.
- New approach: new module `crates/poie-viability/src/energy_generation.rs`
  (not in v57 RUNTIME hash set) exposing
  `apply_energy_interval_general`; legacy `survival.rs` untouched.
- Generalized path discovers the first declared process with positive duration,
  electric-energy output and non-empty occupies; usable only when all occupied
  assets are Available and health >= min_health.
- Added `opt_in_generator_uses_declared_process_and_occupied_asset`: base08
  renamed to `solar-charge`/`solar-array-9` generates; failed array stops.
- viability lib 269 tests; clippy clean. Counts: viability 364 → 365;
  library 995 → 996; total 1011 → 1012.
- Old hardcoded path/conformance remains default; E3 PARTIAL.
