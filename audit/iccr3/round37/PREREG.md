# ICCR-III Round 37 — Seed Witness Ledger Replay

Baseline `970c636f`. Pre-registered acceptance:
- `replay_equipment_seed` replays witness steps from fresh initial state, checks equipment/capabilities/inputs, updates inventory/equipment/capabilities, verifies targets;
- minimum equipment/resource search validates its returned witness before returning;
- regression: press seed replay ends with part=1, press=1, energy=1, duration=1; duplicate final step rejected.
