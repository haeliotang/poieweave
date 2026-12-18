# ICCR-III Round 24 Report — Expansion Proposal Structure Revalidation

Baseline `58ba8481`.

- B6b partial: proposal fields loaded/validated by `ExpansionProposal::load`, but
  callers can build struct literals bypassing validation (phase23 proposal sets
  empty failure modes/construction energy/upkeep).
- Added `ExpansionProposal::validate_structure`: non-empty additions, positive
  finite construction duration, at least one failure mode for every added asset.
- Test `structural_validator_rejects_loaded_shape_without_failure_mode`: loaded
  proposal passes; clearing failure_modes errors Invalid.
- poie-expansion lib 11 tests; existing expansion suites green.
- Counts: poie-expansion 24 → 25; library 999 → 1000; total 1015 → 1016.
- Still open: structural_gain does not call validate_structure or execute costs/
  upkeep/failure modes; bridge test vacuity; E1/E2/E3 integration.
