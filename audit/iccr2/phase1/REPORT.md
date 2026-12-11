# ICCR-II Phase 1 Report — Unified Semantics Audit

Baseline `a80d24b0`.

- Added `docs/iccr2/UNIFIED-SEMANTICS.md` (`iccr2-semantics/1`) fixing the
  authoritative state as canonical Model + checkpoint/outcome.
- Recorded mapping and missing semantics: equipment health, native creation,
  commissioning, capability enforcement, creation log, single inventory
  authority.
- Added bridge tests reproducing the current split:
  `canonical_outcome_requires_adapter_post_sync` and the already-preserved
  scheduler capability-enforcement divergence.
- No engine/schema/certificate change in this phase. Gate 1 and Gate 2 remain
  NOT ESTABLISHED.
