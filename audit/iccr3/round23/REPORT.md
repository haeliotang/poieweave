# ICCR-III Round 23 Report — net_expansion Verdict Accounting

Baseline `f1df5039`.

- Review M2: `net_expansion` added resource quantities across heterogeneous
  units into `inventory_delta`; `maintenance_delta`/`consumed_delta` were
  computed but ignored in verdict; a free extra initial press yielded Positive.
- Added per-resource `resource_deltas: BTreeMap<String,f64>` to
  `ExpansionReport`; verdict now uses unit-safe per-resource non-decline.
- Positive now additionally requires `consumed_delta <= 1e-9` and
  `maintenance_delta <= 1e-9` (no extra burden); any resource decline remains
  Negative.
- Legacy scalar `inventory_delta` retained for compatibility but no longer
  drives verdict.
- Updated old `redundant_press_can_be_positive...` to
  `free_extra_press_is_not_positive_without_construction_accounting`: a free
  injected press is not positive evidence.
- expansion 21 tests pass. Counts unchanged: ICCR 267; library 999; total 1015.
- Still open: structural_gain reachability-only / proposal cost+failure modes
  not executed; bridge test vacuity; B9/E1/E2/E3 integration.
