# ICCR-III Round 25 Report — Opt-In Validated Structural Gain

Baseline `81cd1ef6`.

- Added `poie_expansion::structural::structural_gain_validated`: validates
  proposal structure (additions non-empty, positive finite construction duration,
  failure mode per added asset) before calling legacy `structural_gain`.
- Legacy `structural_gain` unchanged for existing evidence.
- Added `validated_structural_gain_rejects_struct_literal_missing_failure_modes`:
  loaded proposal valid; cleared failure_modes -> Invalid.
- poie-expansion lib 12 tests. Counts: expansion 25 → 26; library 1000 → 1001;
  total 1016 → 1017.
- Still open: gain remains reachability-only (discovery is structural, not
  execution-verified); construction/upkeep/failure-mode simulation not integrated.
