# ICCR-II Phase 111 Report — Historical Scenario Corpus Differential

Baseline `0116280e`.

- Added `historical_corpus` integration test: loads every
  `scenarios/*/model.toml` (10 models), asserts historical models keep
  `native_semantics=false`, then runs the canonical engine twice — once with the
  legacy flag and once with only `native_semantics=true` toggled and no additive
  features enabled — and asserts the debug outcomes are identical.
- All 10 scenario models pass: legacy corpus behavior is unchanged by the
  opt-in native flag when no native features are declared.
- Rebuilding historical engine binaries or comparing against an external
  historical corpus remains NOT ESTABLISHED.
- No canonical engine change; v57 remains chain head.
