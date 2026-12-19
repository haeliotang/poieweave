# ICCR-III Round 40 Report — Witness Replay Energy Budget Enforcement

Baseline `df924bd3`.

- Fixed `replay_equipment_seed` gap: it summed energy_j but ignored
  `base.energy_budget`. It now rejects witnesses whose accumulated energy
  exceeds the budget (1e-9 tolerance), consistent with the capacity solver.
- Added `witness_replay_enforces_energy_budget`: budget 0.5 -> minimum seed
  Infeasible; replay of make-part under 0.5 budget errors "exceeds budget";
  same witness under no budget replays OK.
- ICCR lib 196 tests. Counts: ICCR 277 → 278; library 1014 → 1015; total 1030 → 1031.
- Still model-level replay only; Gate 2 NOT claimed.
