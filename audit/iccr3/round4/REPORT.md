# ICCR-III Round 4 Report — Planner Projection Alignment

Baseline `6b9b8e6d`.

- `graph_from_model` now maps:
  - `model.asset_creations` -> `Recipe.outputs_equipment` (kind/count/verified_on_completion);
  - occupied asset ids -> `Recipe.requires_equipment` kinds;
  - asset health/min_health into `EquipmentInstance` and kind-level `min_health` (max across kind as conservative bound);
  - creation `provides` capabilities into `EquipmentType` capabilities.
- `available_equipment_kinds` now requires Available AND `health >= min_health`.
- Test `graph_from_model_preserves_creation_occupancy_and_health_constraints`:
  degraded lathe is not an available provider; healthy mill is; recipe requires lathe
  kind; press creation output present; press capability `stamp` present.
- Full ICCR suite passes. ICCR tests 256 → 257; library 984 → 985; total 1000 → 1001.
- Still open: wear dynamics, quality/capacity/specific-asset identity in the
  hypergraph projection; engine resume/lifecycle, failed occupied assets,
  robot substitution/hardcoded energy; temporal/expansion/poie-plan semantics.
