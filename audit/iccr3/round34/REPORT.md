# ICCR-III Round 34 Report — 100-Instance Independent Seed Oracle Crosscheck

Baseline `7b1ff631`.

- Added test-local independent oracle (`oracle_reachable`, `oracle_min_added`)
  that performs its own subset enumeration + BFS over inventory/equipment and
  never calls capacity_exact.
- 100 deterministic tiny instances (recipes requiring optional press-a/b/c,
  random raw stock, some with no part-producing recipe) compared:
  both outcomes observed; solver Feasible <=> oracle feasible; returned seed
  cardinality equals oracle minimum; oracle accepts returned seed.
- This advances Gate 2 cross-validation evidence, but still lacks executed
  witness/canonical engine witness, counterfactual removal, full objective set,
  and frozen held-out corpus; Gate 2 NOT claimed.
- ICCR lib 190 tests. Counts: ICCR 271 → 272; library 1008 → 1009; total 1024 → 1025.
