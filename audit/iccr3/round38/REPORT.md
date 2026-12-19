# ICCR-III Round 38 Report — Frozen 100-Instance Seed Corpus Generator

Baseline `e76ddca3`.

- Moved the 100-instance generator out of the test into public
  `seed_search::small_instance_corpus()` with fixed constants
  SMALL_INSTANCE_COUNT=100 and SMALL_INSTANCE_RNG_SEED=0x9e3779b97f4a7c15;
  optional candidate kinds fixed to press-a/b/c.
- Added `small_instance_corpus_is_frozen_and_deterministic` (100, two calls
  equal, contains no-part infeasible instances, targets part=1).
- Existing 100-instance independent-oracle crosscheck now consumes this corpus.
- ICCR seed_search tests 9 pass. Counts: ICCR 275 → 276; library 1012 → 1013;
  total 1028 → 1029.
- Corpus is code-frozen only, no external content hash/manifest yet; still no
  canonical-engine witness execution. Gate 2 NOT claimed.
