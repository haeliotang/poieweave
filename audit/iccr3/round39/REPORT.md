# ICCR-III Round 39 Report — Seed Corpus Pinned SHA-256 Manifest

Baseline `f33834c5`.

- Added test-local `corpus_sha256()` helper (SHA-256 via dev-dependency over canonical JSON of the
  frozen 100-instance `small_instance_corpus`).
- Test pins digest:
  `45fdad5607b4d687b704d4b4c69049a2af174f2e2d4b2a7d62f8708ef739145a`.
- Manifest: `audit/iccr3/round39/INSTANCE-MANIFEST.json` (count=100,
  RNG seed=0x9e3779b97f4a7c15, optional kinds press-a/b/c, digest).
- Counts: ICCR 276 → 277; library 1013 → 1014; total 1029 → 1030.
- Still model-level witness only, no canonical engine execution; Gate 2 NOT claimed.
