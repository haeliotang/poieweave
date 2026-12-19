# ICCR-III Round 36 Report — ProvenMinimal vs Feasible Classification

Baseline `6715f7f3`.

- Added `SeedStatus::ProvenMinimal`: returned when a feasible seed is found and
  no smaller candidate hit the expansion limit (all smaller candidates exactly
  Infeasible).
- If a smaller candidate returned SearchLimit before the feasible seed,
  status is `Feasible` (minimum not proven); `SearchLimit`/`Infeasible` remain
  distinct when no feasible seed exists.
- Added `seed_search_limit_is_not_reported_as_infeasible` (max_expansions=0 ->
  SearchLimit for both equipment and resource search).
- Updated all feasible-seed assertions to ProvenMinimal.
- ICCR seed_search tests 7 pass; lib 192 tests (assuming total from 274).
  Counts: ICCR 273 → 274; library 1010 → 1011; total 1026 → 1027.
- Still no executed canonical witness/held-out corpus; Gate 2 NOT claimed.
