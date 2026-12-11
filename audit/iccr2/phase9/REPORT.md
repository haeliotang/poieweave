# ICCR-II Phase 9 Report — Three-Generation Native Reproduction

Baseline `4faa0854`.

- `CreatedAsset.parents` + `Model.asset_lineage` record the providers used to
  create each asset.
- Capability provider selection is deterministic: most recently created healthy
  `Available` provider, so reproduction forms generations.
- Integration test runs three native `make-press` steps in one canonical group:
  gen1 is created from the bootstrap press, gen2 from gen1, gen3 from gen2.
- v47 frozen; v48 issued. Legacy semantics unchanged.
