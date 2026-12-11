# ICCR-II Phase 6 Report — Repair and Scrap Lifecycle

Baseline `3824c32d`.

- Added additive `[[process_repair]]` (process, kind, restore_health) and
  `[[process_scrap]]` (process, kind) tables.
- Canonical step completion can repair Failed assets of a kind back to
  Available with restored health and provider registration, or scrap
  Failed/Unknown assets (removing assets, health entries and provider edges).
- `NativeEngineOutcome.lifecycle_assets` records repair/scrap transitions.
- Tests: repair restores capability and production proceeds; scrap removes the
  asset and the next step is blocked with `capability_missing`.

## Honest limitations

Failure is still injected by status, not automatically from wear; degraded
policies, capacity and authorization are not enforced.

## Legacy semantic preservation

All ICCR-II enforcement/lifecycle behaviour is gated by an additive
`native_semantics: bool` model flag (default false). Historical models and
certificate replays keep their original semantics; N15 and N21R frozen
experiments still pass. ICCR-II models opt in explicitly.
