# ICCR-II Phase 29 Report — Construction Loss and Maintenance Cost

Baseline `9ab4704d`.

- Shared `poie-expansion` structural evaluation now demonstrates a
  construction-period critical service loss: when construction occupies the only
  press, the previously candidate `obtain:part` goal is reported as lost at
  `DuringConstruction`.
- Native expansion metrics include repair material consumption: a repair task
  consuming one steel unit is reflected in `consumed`, and a run with the same
  output plus repair cost is classified **Zero**, never Positive.
- Tests:
  - `construction_phase_service_loss_is_reported`
  - `repair_material_cost_is_counted_as_maintenance_in_expansion_metrics`
- Opportunity cost, external dependency pricing and future reproduction
  potential remain NOT ESTABLISHED.
- No engine change; v51 remains chain head.
