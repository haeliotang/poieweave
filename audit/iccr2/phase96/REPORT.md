# ICCR-II Phase 96 Report — Structural Occupancy Mutants and Adequacy

Baseline `72207145`.

- Added `occupancy_structural_mutants_are_detected`: independent Python
  reference scenario with press creation + stamping; baseline has zero mismatch;
  mutating occupancy process, assets and interval are each detected with
  `occupancy[...]` fields.
- Declared mutant campaigns now total 58/58 detected (7 pre-registered held-out,
  24 seeded snapshot, 24 random production graph, 3 structural occupancy),
  score 1.0 against the pre-registered 1.0 threshold covering 10 operator
  categories; manifest recorded in `mutation-adequacy.json`.
- Mutation adequacy beyond these declared campaigns (arbitrary programs and
  program transformation operators) remains NOT ESTABLISHED.
- No engine change; v56 remains chain head.
