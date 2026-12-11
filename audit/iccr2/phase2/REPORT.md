# ICCR-II Phase 2 Report — Native Creation First Slice

Baseline `b6a8fdfc`.

- Added `CreatesAssetDoc`/`CreatedAssetSpec` to ontology with serde defaults;
  old models still parse and normalize to an empty creation map.
- Added `Model.asset_creations` and validation.
- Added engine `CreatedAsset` + `NativeEngineOutcome` and
  `run_engine_with_repair_group_native`.
- Step completion in explicit groups now inserts a fresh canonical asset with
  deterministic identity, status `Unknown`, provides/verification metadata and
  creation record; process inputs/outputs remain the only material/energy path.
- Tests: ontology normalization + canonical native creation transaction.

## Honest limitations

Creation is not yet persisted through checkpoint/resume (the replay path passes
a discard buffer), the scheduler cannot schedule newly created assets in the
same run, and commissioning/capability enforcement are absent. Gate 1 stays
PARTIAL, Gate 2 NOT ESTABLISHED.
