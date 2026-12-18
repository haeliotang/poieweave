# ICCR-III Round 14 Report — Runner Engine Resources Health Filter

Baseline `a8d6a021`.

- M-3 from independent review: `iccr-user-run` built engine `resources` and
  `alternative_pool` from `status == Available` only, so a degraded/below-min
  asset could be handed to the engine as a scheduling resource even though the
  planner excluded it. Now filters `Available && health >= min_health`, matching
  `available_equipment_kinds` and canonical `usable_provider`.
- model_cli 8 tests pass. No test count change (ICCR 265; library 993; total 1009).
- Remaining: M-2 `capacity_exact` grants still recipe-wide (no equipment-kind
  binding); E1/E2/E3; poie-plan multi-goal; expansion; certificate semantics.
