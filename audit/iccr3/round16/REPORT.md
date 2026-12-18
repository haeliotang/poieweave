# ICCR-III Round 16 Report — Bind Capacity Grants to Provider Equipment Kind

Baseline `6f50b4fb`.

- Closed review M-2: `capacity_exact` previously applied recipe-wide
  `grants_capabilities` whenever any positive equipment output existed, without
  binding to the kind that provides the capability.
- Added `CapacityProblem.equipment_capabilities:
  BTreeMap<String, BTreeSet<String>>` (serde default). On firing, capabilities
  are granted only when a produced equipment kind maps to that capability and
  the recipe declares it in grants_capabilities.
- Added `capability_grant_requires_provider_kind_binding`: unbound recipe claim
  is Infeasible; after mapping `magic-machine -> {magic}`, Optimal.
- capacity_exact 8 tests pass. ICCR 265 → 266; library 993 → 994; total 1009 → 1010.
- Remaining Gate 0: E1 resume, E2 occupancy/substitution, E3 energy, expansion
  gain costs, certificate verifier semantics, poie-plan B9 (negative round 15).
