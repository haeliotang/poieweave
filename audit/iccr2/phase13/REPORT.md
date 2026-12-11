# ICCR-II Phase 13 Report — Lineage/Health Trace Persistence

Baseline `fa8f3585`.

- Creation trace now also emits `asset_lineage` entries (child + parents).
- Step wear emits `asset_health` trace entries (asset id + post-wear health).
- `rehydrate_created_assets` restores created assets, lineage edges and health
  values; re-running is idempotent for assets and lineage.
- Tests: rehydrated lineage equals creation parents; native run with wear
  rehydrates health below baseline.
- v48 frozen; v49 issued. Legacy semantics unchanged.
