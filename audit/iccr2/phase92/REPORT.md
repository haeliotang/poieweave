# ICCR-II Phase 92 Report — Scrap-to-Material Recycling Accounting

Baseline `fe1c5af2`.

- Added `recycling::{AssetMaterial, ScrapRecovery}`: a retired asset kind has a
  material composition; `recycle(efficiency)` splits recovered/lost materials
  with exact mass conservation; `can_rebuild(requirements)` checks whether the
  recovered materials cover a replacement build.
- Tests: 8 steel + 2 copper at 50% yields 4 steel + 1 copper recovered and 5 lost
  (total 10 conserved); recovered material covers manual press (2 steel) and
  fails for 5 steel or missing material; efficiency outside [0,1] or NaN
  rejected.
- The canonical engine's scrap step currently removes the failed asset without
  producing recovered materials; wiring recovery into the engine remains NOT
  ESTABLISHED.
- No canonical engine change; v55 remains chain head.
