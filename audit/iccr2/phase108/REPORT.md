# ICCR-II Phase 108 Report — Outcome-Only Scrap Distinction (v57)

Baseline `0eb88d31`.

- Canonical engine change: `NativeEngineOutcome` now carries
  `scrapped_assets`; the scrap step records each scrapped asset transaction in
  addition to lifecycle observations. `scrap_assets_for_step` and the two step
  material paths thread the scrapped set through the native execution entry.
- `lifecycle_events_from_native` now emits Failed then Scrapped when the
  outcome's scrapped record matches the lifecycle Failed observation (id, kind,
  timestamp). The previous model-based wrapper delegates to the outcome-only
  export; the scrap integration test asserts outcome-only export contains
  Scrapped without model metadata and that the stream audits with scrapped=1.
- Engine changed -> v56 frozen (41 hashes), v57 issued (41 certs). Historical v56
  verifier, active v57 verifier and tamper controls pass; check-all/CI wired.
- Multi-run lifecycle merging and recovery histories for assets that never
  entered lifecycle observations remain NOT ESTABLISHED.
