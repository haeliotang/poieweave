# ICCR-III Round 22 Report — Expansion Integration Flow Units

Baseline `c4082d15`.

- Closed review M-3 (energy unit half): `expansion_integration::model_from_graph`
  declared `electric-energy` resource in `J` but formatted every process flow as
  `"<amount> item"`, so energy graphs could not round-trip correctly.
- Added `flow_unit` and used it for recipe inputs/outputs; non-energy remains
  `item`, electric-energy is `J`.
- Added `electric_energy_flows_round_trip_in_joules_not_items`: energy recipe
  with 5.0 J input loads into Model and recovers the 5.0 J flow.
- ICCR lib 185 tests pass. Counts: ICCR 266 → 267; library 998 → 999;
  total 1014 → 1015.
- Remaining expansion issues (structural-only gain, proposal costs/failure modes
  unevaluated, net_expansion scalar accounting) remain OPEN.
