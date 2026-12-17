# ICCR-II Phase 101 Report — Scrap-vs-Failure Lifecycle Export

Baseline `c5f2cd57`.

- Added `lifecycle_events_with_scraps(native, model)`: uses model scrap
  specifications to recognize failed lifecycle observations produced by a scrap
  process (process/kind match) and emits Failed followed by Scrapped at the same
  timestamp. Without the model, scrap and failure remain indistinguishable in
  native outcomes.
- Test: pre-failed bootstrap press is scrapped with recovered steel; the
  exported stream contains Failed then Scrapped and passes `audit_lifecycle`
  (scrapped=1, assets=1).
- Outcome-only scrap/failure distinction without model metadata and multi-run
  lifecycle merging remain NOT ESTABLISHED.
- No canonical engine change; v56 remains chain head.
