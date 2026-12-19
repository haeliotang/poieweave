# ICCR-III Round 41 — Seed Witness Canonical Engine Bridge (Single Instance)

Baseline `dc7537cc`. Pre-registered acceptance:
- a canonical engine run executes the press-seed witness: final part >= 1;
- the same model without press cannot produce part (error or final part <1);
- model_from_graph + run_engine_with_repair_group are used, no legacy engine edits.
