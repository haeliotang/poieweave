# ICCR-II Phase 36 Report — Held-Out Mutant Suite

Baseline `6cc3b77b`.

- Pre-registered seven held-out mutants in `heldout-mutants.json`: created id,
  created lineage parents, creation timestamp, inventory, energy ledger, firing
  order and an extra creation event.
- Test `heldout_semantic_mutants_are_all_detected` builds the canonical
  three-generation snapshot and the independent reference snapshot, asserts a
  clean baseline, then applies every pre-registered mutant and requires a
  mismatch naming the mutated field.
- All seven mutants are detected; no mutation is silently ignored.
- Broader mutation-score campaigns and automatic mutant generation remain NOT
  ESTABLISHED.
- No engine change; v52 remains chain head.
