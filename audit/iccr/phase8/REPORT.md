# ICCR Phase 8 Report — Canonical Engine Bridge

Baseline `494f78f5`.

Added `crates/poie-iccr/tests/canonical_bridge.rs` with dev-dependencies
`poie-ontology` and `poie-viability`:

- converts ICCR resources/lots/equipment/recipes into a canonical `ModelDoc`;
- maps recipes to an `ExplicitRepairGroup` with sequential tasks;
- executes the multi-level `ore -> steel -> press` chain and commissioning task
  through `run_engine_with_repair_group`;
- transfers canonical inventory/equipment markers back into ICCR runtime state;
- verified commissioning marker creates a verified equipment instance; an
  unverified marker never does.

## Known divergence (negative result preserved)

The canonical explicit-group scheduler does not enforce ICCR recipe
`requires_capabilities`; a graph without any verified provider still completes.
The test `canonical_engine_does_not_enforce_iccr_capability_requirements`
records this. ICCR capability gating remains authoritative at the bridge/runtime
layer. Engine-native enforcement is NOT ESTABLISHED.

## Honest scope

This is an adapter-level integration, not engine-native equipment creation. The
engine never creates assets; commissioning is represented as verified/unverified
resource markers and translated by ICCR.

Certificate impact: adding `poie-ontology`/`poie-viability` dev-dependencies
changes `Cargo.lock`; v38 was frozen at
`audit/iccr/phase8/historical/v38-certificate-hashes.json` and 41 v39
successors were issued. v39 verifier and tamper controls pass.
