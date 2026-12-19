# ICCR-III Round 38 — Frozen 100-Instance Seed Corpus Generator

Baseline `e76ddca3`. Pre-registered acceptance:
- `small_instance_corpus()` deterministically generates exactly 100 tiny seed problems from fixed RNG seed and rule;
- corpus is deterministic across calls; contains no-part infeasible cases; oracle crosscheck test consumes the frozen corpus.
