# ICCR-II Phase 5 Report — Health Sidecar and Health-Aware Enforcement

Baseline `7690f284`.

- Added additive `[[asset_health]]` (`health`, `min_health`) and
  `[[process_wear]]` (`process`, `per_use`) tables; historical models default to
  health 1.0 / min 0.0 / no wear.
- Model normalizes `asset_health` and `process_wear`; created assets and
  rehydrated assets get default health entries.
- Step enforcement now requires an `Available` provider whose health is at or
  above `min_health`.
- Step completion applies per-use wear to occupied assets and capability
  providers; wear can make a provider unusable.
- Test `asset_health_wear_blocks_later_capability_use`: first production step
  wears the only provider below its minimum; the next step terminates
  `Blocked("capability_missing...")`.

## Honest limitations

Repair/scrap do not yet restore or retire health; quality and capacity are not
enforced; health is a sidecar, not yet part of the asset's serialized lifecycle.
