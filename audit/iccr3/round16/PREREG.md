# ICCR-III Round 16 — Bind Capacity Grants to Provider Equipment Kind

Baseline `6f50b4fb`. Pre-registered acceptance:
- `CapacityProblem.equipment_capabilities` maps equipment kind -> capabilities;
- `grants_capabilities` is effective only for a produced equipment kind whose mapping contains the capability;
- regression added; capacity_exact suite green.
