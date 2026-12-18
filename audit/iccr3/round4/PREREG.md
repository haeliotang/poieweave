# ICCR-III Round 4 — Planner Projection Alignment

Baseline `6b9b8e6d`. Pre-registered acceptance:
- `graph_from_model` preserves process `creates_asset` outputs, kinds of `occupies` assets, per-asset health/min_health, and creation-provided capabilities;
- `available_equipment_kinds` excludes non-Available / below-min assets;
- regressions added; full ICCR suite stays green.
Out of scope: wear dynamics, quality/capacity/authorization identity in hypergraph; engine resume fixes.
