# ICCR-III Round 34 — 100-Instance Independent Seed Oracle Crosscheck

Baseline `7b1ff631`. Pre-registered acceptance:
- test-local independent BFS oracle enumerates optional equipment subsets without calling capacity_exact;
- 100 deterministic tiny instances include feasible and infeasible cases;
- solver status matches oracle feasibility; returned seed cardinality equals oracle minimum and oracle accepts returned seed.
