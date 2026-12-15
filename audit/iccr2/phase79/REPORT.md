# ICCR-II Phase 79 Report — Historical Phase21r Checkpoint Migration

Baseline `5e13b64f`.

- Added `legacy_research_checkpoint::migrate_phase21r_checkpoint` for the real
  historical fixture `audit/phase21r/external/checkpoint.json`.
- Explicit lossy mapping: at -> at_s, completed_A/unfinished_B -> synthetic task
  lists, failed_asset -> Failed asset status, scalar inventory ->
  `legacy-inventory-total`, restoration_target preserved, old 16-hex state hash
  recorded in provenance; a fresh canonical v12 commitment is computed.
- Integration test migrates the fixture, saves the v12 checkpoint, verifies it
  under the trusted hash, reloads it and checks preserved fields.
- Semantic equivalence between the legacy scalar research state and a canonical
  state remains NOT ESTABLISHED (the mapping is explicitly lossy).
- No engine change; v55 remains chain head.
