# ICCR-III Round 30 — Gate 2 Minimum Equipment Seed Search Foundation

Baseline `588bf5fc`. Pre-registered acceptance:
- new `poie_iccr::seed_search::minimum_equipment_seed` enumerates optional equipment subsets by cardinality using exact capacity solver;
- returns minimal feasible subset + witness steps, Infeasible, or SearchLimit (never conflated);
- regression with 3 optional kinds finds `press` as size-1 seed; no-seed Infeasible.
