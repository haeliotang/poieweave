# ICCR-II Phase 30 Report — Capacity Enforcement

Baseline `8401aaac`.

- Added `capacity_required` to `ProcessDoc` and normalized
  `Model.process_capacity_required`.
- Canonical step enforcement rejects a process when an occupied asset's
  capacity is below the process requirement (`capacity_missing`).
- Test: robot capacity 2 + required 2 completes; capacity 1 + required 2 blocks.
- Quality enforcement remains NOT ESTABLISHED.
- v51 frozen; v52 issued.
