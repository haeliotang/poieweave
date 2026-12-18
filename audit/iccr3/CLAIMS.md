# ICCR-III Claims (Round 1)

Machine-readable: `STATUS.json.claims_verified`; round evidence in this
directory. No ICCR-III capability Gate (1–13) is claimed.

## Verified this round

- `iccr2_phase113_completion_claim_retracted`: ICCR-II phase113 completion
  claim refuted and retracted; authoritative status restored to NOT YET
  ACHIEVED. Evidence: `CORRECTION-ICCR2.md`, `audit-status.md`,
  `audit/iccr2/STATUS.json`, `audit/iccr2/phase113/SUPERSEDED.md`.
- `capacity_exact_energy_dominance_and_capability_grant_fixed`: two baseline
  solver defects fixed with regression tests. Evidence:
  `crates/poie-iccr/src/capacity_exact.rs` tests
  `lower_energy_path_to_same_state_is_not_pruned` and
  `capability_grant_requires_equipment_output`.
- `certificate_chain_completeness_pinned_manifest`: 17 versions × 41 claims,
  freeze membership, predecessor links and pinned manifest verified. Evidence:
  `cert-chain-manifest.json`, `scripts/check-certificate-chain.py`.
- `iccr3_contract_files_created`: all seven pre-registered ICCR-III files plus
  acceptance/status and this claims register exist and pass their checker.

## Not claimed

Everything in `NON-CLAIMS.md` and all `NOT_STARTED` Gates.

## Round 2 verified (see `round2/REPORT.md`)

- `iccr_user_run_postcondition_and_failure_exit`: `iccr-user-run` reports
  `executed:true` only for CompletedHorizon + met target; blocked/shortfall runs
  exit 1. Tests: `single_command_user_runner_rejects_blocked_execution`,
  `single_command_user_runner_rejects_fractional_target_shortfall`.
- `production_plan_unverified_equipment_rollback_run_budget_and_authorization_fixes`:
  five unit regressions for unverified equipment, failed-producer rollback,
  repeated-run budget, initial-equipment authorization bypass and Unauthorized
  producer propagation.

## Round 3 verified (see `round3/REPORT.md`)

- `exact_plan_state_space_bfs_equipment_health_order_fixes`: BFS fixed-point
  state-space exact planner enforces `requires_equipment`, initial health and
  order-independent capability creation; exact-oracle/boundary suites pass.

## Round 4 verified (see `round4/REPORT.md`)

- `graph_from_model_preserves_creation_consumes_equipment_and_health`: preserves
  creation outputs, occupied-equipment kinds, per-asset health/min_health and
  creation capabilities; `available_equipment_kinds` filters healthy Available
  assets only.

## Round 5 verified (see `round5/REPORT.md`)

- `production_plan_non_integer_quantities_fail_closed`: non-integer recipe or
  initial-inventory amounts return `PlanError::UnsupportedAmount`; `iccr-user-run`
  reports feasible:false and exits non-zero instead of under-delivering.

## Round 6 verified (see `round6/REPORT.md`)

- `temporal_replan_absent_kind_failures_ignored`: absent equipment-kind failure
  events no longer interrupt temporal runs.
- `iccr_plan_check_uses_canonical_projection_and_declares_planning_only`: planner
  CLI now uses library model_graph projection and marks execution_verified:false.

## Round 7 verified (see `round7/REPORT.md`)

- `iccr_user_run_already_satisfied_target`: no-op target reports
  AlreadySatisfied/executed true/exit 0 instead of empty-group failure.

## Round 8 verified (see `round8/REPORT.md`)

- `resume_lifecycle_state_applied_to_committed_model`: resume applies native
  step materials to the committed model instead of a discarded transient copy;
  resume trace serialization remains open.
