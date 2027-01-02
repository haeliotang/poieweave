# ICCR-III Claims (Round 1)

Machine-readable: `STATUS.json.claims_verified`; round evidence in this
directory. No ICCR-III capability Gate (1–13) is claimed as passed.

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
  `single_command_user_runner_rejects_non_integer_planner_quantity`.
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

## Round 8 negative result (see `round8/REPORT.md`)

- Applying resume lifecycle changes to `committed` broke 9 Linux conformance jobs
  (N21-R etc.); reverted, E1 remains open. No verified claim added.

## Round 9 verified (see `round9/REPORT.md`)

- `round9_independent_review_recorded`: independent review found BLOCKERs B-1..B-4
  and H-1/H-2 in prior Gate 0 fixes.
- `review_blockers_b1_b2_b3_addressed`: model_graph capability over-grant fixed,
  exact_plan settle off-by-one fixed, fractional waste/override validation fixed;
  B-4/H-1 remain open.

## Round 10 verified (see `round10/REPORT.md`)

- `temporal_replan_stale_failures_not_reapplied`: stale pre-replan failure events
  are not re-applied to newly created equipment.
- `capacity_exact_irrelevant_recipe_does_not_force_infeasible`: removed unsound
  static equipment precheck; BFS decides only on fired recipes.

## Round 11 verified (see `round11/REPORT.md`)

- `production_plan_visiting_leak_fixed`: visiting marker removed on all
  ensure_equipment exits.
- `production_plan_disallowed_created_equipment_rejected`: authorized recipe
  cannot create disallowed equipment kinds or capabilities.

## Round 12 verified (see `round12/REPORT.md`)

- `iccr_user_run_noop_does_not_claim_executed`: no-op target reports
  executed:false / already_satisfied:true, not executed:true.
- `findings_nonclaims_round12_sync`: F5/F6 and NON-CLAIMS reflect rounds 2–11
  and open F11–F14.

## Round 13 verified (see `round13/REPORT.md`)

- `exact_plan_dead_feasible_variant_removed`: removed unreachable Feasible
  variant and its match arms; Optimal/SearchLimit/Infeasible remain.

## Round 14 verified (see `round14/REPORT.md`)

- `iccr_user_run_engine_resources_health_filtered`: runner engine resources and
  alternatives exclude assets below min_health.

## Round 15 negative result (see `round15/REPORT.md`)

- Joint stock deduction changed frozen H2c dev replay outputs; reverted, B9 stays open.

## Round 16 verified (see `round16/REPORT.md`)

- `capacity_exact_grants_bound_to_provider_equipment_kind`: grants require an
  equipment kind mapped to the capability, not merely any positive output.

## Round 17 negative result (see `round17/REPORT.md`)

- Generalized generator discovery changed conformance/golden energy outputs; reverted.

## Round 18 verified (see `round18/REPORT.md`)

- `poie_plan_opt_in_stock_accounting_preserves_legacy_plan`: new
  `plan_with_stock_accounting` deducts allocations across goals while legacy
  `plan` preserves frozen H2c baseline semantics.

## Round 19 verified (see `round19/REPORT.md`)

- `energy_generation_opt_in_general_module_preserves_legacy`: new opt-in
  generalized generator path tested; legacy hardcoded path and conformance
  baselines preserved.

## Round 20 verified (see `round20/REPORT.md`)

- `strict_occupancy_validator_new_module`: new `occupancy_v2` validates
  availability/health/capacity and explicit alternatives; legacy engine frozen.

## Round 21 verified (see `round21/REPORT.md`)

- `process_energy_flow_semantics_outputs_add_new_module`: new
  `energy_flows_v2` treats electric-energy outputs as generation instead of
  consumption; legacy engine frozen.

## Round 22 verified (see `round22/REPORT.md`)

- `expansion_integration_energy_flows_use_joules`: graph->Model expansion
  integration formats electric-energy flows in J and round-trips them.

## Round 23 verified (see `round23/REPORT.md`)

- `net_expansion_unit_safe_and_burden_sensitive_verdict`: per-resource deltas,
  consumed/maintenance burden required for Positive; free extra press rejected.

## Round 24 verified (see `round24/REPORT.md`)

- `expansion_proposal_structure_revalidation`: struct-literal proposals can be
  revalidated for additions, construction duration and failure modes.

## Round 25 verified (see `round25/REPORT.md`)

- `structural_gain_validated_opt_in_entry`: validated structural gain entry
  rechecks failure modes/construction; legacy path untouched.

## Round 26 verified (see `round26/REPORT.md`)

- `group_occupancy_validation_helper`: group-level precheck rejects tasks whose
  occupied asset is failed; legacy engine untouched.

## Round 27 verified (see `round27/REPORT.md`)

- `strict_runner_wrapper_rejects_failed_occupancy_before_legacy`: opt-in wrapper
  rejects failed occupied assets for no-alternative tasks before legacy engine.

## Round 28 verified (see `round28/REPORT.md`)

- `robot_alternative_usability_validation`: tasks with alternatives require at
  least one usable alternative; strict runner enforces it before legacy call.

## Round 29 verified (see `round29/REPORT.md`)

- `iccr_user_run_uses_strict_runner_precheck`: user-facing runner now goes
  through strict occupancy/alternative prechecks before legacy execution.

## Round 30 verified (see `round30/REPORT.md`)

- `minimum_equipment_seed_search_foundation`: exact subset search over optional
  equipment kinds returns minimal feasible seed + witness steps or Infeasible/
  SearchLimit distinctly. Gate 2 not claimed.

## Round 31 verified (see `round31/REPORT.md`)

- `seed_pareto_frontier_small_instance`: small-instance subset search returns
  non-dominated seeds on equipment count/energy/duration. Gate 2 not claimed.

## Round 32 verified (see `round32/REPORT.md`)

- `minimum_initial_resource_seed_search`: minimum absolute initial amount of one
  resource with exact solver; Feasible/Infeasible/SearchLimit distinct.

## Round 33 verified (see `round33/REPORT.md`)

- `seed_pareto_frontier_tradeoff_test`: two alternative single-equipment seeds
  with energy/duration tradeoff remain non-dominated.

## Round 34 verified (see `round34/REPORT.md`)

- `seed_search_100_instance_independent_oracle_crosscheck`: 100 tiny seed
  instances match an independent test-local BFS oracle on feasibility and
  minimum seed cardinality. Gate 2 not claimed.

## Round 35 verified (see `round35/REPORT.md`)

- `seed_counterfactual_removal_test`: removing critical press from optional
  candidates yields Infeasible; redundant gantry does not change minimum seed.

## Round 36 verified (see `round36/REPORT.md`)

- `seed_proven_minimal_vs_feasible_classification`: ProvenMinimal only when all
  smaller candidates exactly exhausted; prior SearchLimit yields Feasible;
  budget 0 yields SearchLimit not Infeasible.

## Round 37 verified (see `round37/REPORT.md`)

- `seed_witness_ledger_replay`: seed witnesses replay step-by-step over a fresh
  initial state with equipment/capability/input checks and target verification;
  search validates returned witnesses before returning.

## Round 38 verified (see `round38/REPORT.md`)

- `frozen_100_instance_seed_corpus_generator`: deterministic 100-instance tiny
  seed corpus exposed as `small_instance_corpus`; consumed by oracle crosscheck.

## Round 39 verified (see `round39/REPORT.md`)

- `seed_corpus_pinned_sha256_manifest`: SHA-256 pinned for the frozen
  100-instance seed corpus; manifest records count/seed/digest.

## Round 40 verified (see `round40/REPORT.md`)

- `witness_replay_energy_budget_enforcement`: witness replay rejects accumulated
  energy over base.energy_budget; seed search reports Infeasible for tight budget.

## Round 41 verified (see `round41/REPORT.md`)

- `seed_witness_canonical_engine_single_instance`: press seed witness runs via
  canonical engine and produces part; without press canonical run cannot.

## Round 42 verified (see `round42/REPORT.md`)

- `all_feasible_corpus_seeds_execute_witness_via_canonical_engine`: 81 feasible
  seeds in the frozen 100-instance corpus execute through canonical engine and
  cover targets; 19 infeasible are solver/oracle-infeasible.

## Round 43 verified (see `round43/REPORT.md`)

- `seed_component_irreplaceability_refuted_and_corrected`: corpus case 3 is the
  counterexample; the corrected property holds on the corpus.
- `successor_kernel_ten_invariants_fail_closed`,
  `successor_kernel_120_crash_points_exactly_once`,
  `successor_kernel_matches_legacy_on_81_witnesses`: `crates/poie-evolution/tests`.

## Round 44 verified (see `round44/REPORT.md`)

- `bounded_metabolism_1000_cycles_32_seeds_8_classes`,
  `rebuild_kit_and_spares_outperform_lean`,
  `ten_generation_causal_reproduction_with_removals`,
  `independent_reference_agrees_on_1665_runs_and_1000_networks`: one world,
  bounded horizon, reproduced by `reference/round44.sh`.
  `rebuild_kit_and_spares_outperform_lean` holds **in the machine shop only**:
  it did not replicate in the process plant (Round 51).

## Round 45 verified (see `round45/REPORT.md`)

- `differential_test_catches_418_of_425_mutants_rest_equivalent`,
  `forged_certificates_refused_by_both_verifiers`,
  `200_random_crashes_recover_exactly`,
  `no_successor_without_tools_or_material_144_removals`,
  `counterexamples_reduce_and_replay`: reproduced by `reference/round45.sh`.

## Round 46 verified (see `round46/REPORT.md`)

- `pathway_discovery_solves_126_of_126_solvable_novel_goals`,
  `no_infeasible_goal_or_forged_plan_accepted`,
  `designs_revised_after_refuting_experiment`: one network schema, reproduced by
  `reference/round46.sh`.

## Round 47 verified (see `round47/REPORT.md`)

- `directed_development_outperforms_expansion_when_space_is_scarce`,
  `fully_costed_multi_generation_gain_exists`: one shop, reproduced by
  `reference/round47.sh`. Negative result: with scarce ore development has no
  advantage over adding machines.
  `directed_development_outperforms_expansion_when_space_is_scarce` holds **in
  the machine shop only**: in the process plant it missed the registered
  threshold (Round 52).

## Round 48 verified (see `round48/REPORT.md`)

- `no_proper_subset_of_small_specialist_federations_can_last`,
  `trade_raises_output_when_endowments_differ`,
  `single_builder_loss_cascades_and_a_second_builder_protects`: one family of
  simulated worlds, reproduced by `reference/round48.sh`. Negative results:
  imposed one-stage specialization produced less than autarky, and with two
  builders it was not shown to be riskier than trade among generalists.
  `trade_raises_output_when_endowments_differ` holds **among machine shops
  only**: among eight process plants it did not replicate (Round 53).

## Round 49 verified (see `round49/REPORT.md`)

- `kernel_infrastructure_budgets_and_orders_match_reference_on_1000_networks`,
  `limits_mutants_76_of_80_caught_rest_equivalent`: reproduced by
  `reference/round49.sh`.
- `gate1_unified_state_space_on_the_successor_kernel`: the first gate claimed,
  for the successor kernel only.

## Round 50 verified (see `round50/REPORT.md`)

- `minimum_seeds_of_200_small_workshops_agree_with_independent_solver`,
  `removing_any_part_of_an_irreducible_seed_prevents_start_up`,
  `loss_tolerant_seeds_survive_more_accidents`: reproduced by
  `reference/round50.sh`.
- `gate2_minimum_seed_search_on_small_instances`: Gate 2, for exhaustively
  enumerated small workshops on the successor kernel only.

## Round 51 verified (see `round51/REPORT.md`)

- `bounded_metabolism_holds_in_a_second_world_32_seeds_8_classes`,
  `ten_generation_causal_reproduction_holds_in_a_second_world`,
  `independent_reference_agrees_on_2465_plant_runs`: the process plant, same
  author and planner as the shop, reproduced by `reference/round51.sh`.
- Not claimed: `kit-and-spares` did not outperform `lean` in the plant (5:6,
  p = 0.73), and `fuel-reserve` did not reach the registered threshold (7:2,
  p = 0.09).

## Round 52 verified (see `round52/REPORT.md`)

- `fully_costed_multi_generation_gain_exists_in_a_second_world`,
  `independent_reference_agrees_on_320_plant_tournament_runs`: the evolving
  process plant, reproduced by `reference/round52.sh`.
- Not claimed: in the plant directed development did not significantly
  outperform expansion when crowded (21:11, p = 0.055), nor `fixed` in both
  environments, and was not shown to cost survival (4:2).

## Round 53 verified (see `round53/REPORT.md`)

- `no_proper_subset_of_small_specialist_plant_federations_can_last`,
  `single_builder_loss_cascades_and_a_second_builder_protects_in_plant_federations`,
  `uneven_endowments_raise_trade_gains_and_division_of_labour_in_plant_federations`,
  `independent_reference_agrees_on_576_plant_federation_runs`: federations of
  process plants, reproduced by `reference/round53.sh`.
- Not claimed: among eight plants trade did not raise output over autarky
  (7:9), cut roads did not cost specialists more than traders (5:11), and the
  two comparisons of specialists with traders and with autarky were not
  significant.

## Rounds 54 and 55 (see `round54/REPORT.md`, `round55/REPORT.md`)

- Round 54 is **FAIL as registered**: its negative control assumed that a
  lasso without its first cycle move is never a lasso. Round 55 registers and
  passes the corrected control.
- `sustained_operation_proven_by_lasso_or_refuted_by_saturation_for_144_toy_worlds`:
  80 workbench worlds can export for ever (a schedule that returns to its
  shape, replayed by the reference) and 64 cannot (a finite graph without an
  exporting cycle, rebuilt by the reference), although closure calls all 144
  closed. Conditional on two lemmas that are argued and tested, not
  mechanically proven; reproduced by `reference/round54.sh`.
- `critical_life_of_the_workbench_family_is_10_for_all_scanned_parameters`:
  for the scanned family only.
- `two_implementations_agree_on_1930_spoilt_lassos`: reproduced by
  `reference/round55.sh`.
- Not claimed by these two rounds: anything about the machine shop, the
  process plant or federations; any best rate; any world with disturbances to
  come. A long run is shown *not* to be evidence of sustainability (`deep`:
  11,998 ticks).

## Round 56 (see `round56/REPORT.md`, `round56/DEFINITIONS.md`)

- `shop_and_plant_sustained_or_refuted_by_certificate_in_214_of_374_worlds`:
  with machine life, fuel heat and the share of good pieces scaled, 64 worlds
  have a schedule that goes on for ever and 150 have none; 160 stay unknown.
  No world has both certificates.
- `rate_bounds_proven_by_a_second_implementation_in_609_worlds`: a linear
  bound on the exports of every schedule, with its multipliers. A bound of
  zero refutes worlds of any number of states.
- `rate_bound_is_necessary_and_not_sufficient`: against exact enumeration it
  finds 26 of 135 unsustainable small worlds and never condemns one of the 98
  sustainable.
- Refuted hypothesis: that at 35 per cent good pieces the shop is refuted at
  every life; lives 75 and 90 per cent stay unknown.
- Conditional on lemmas and a reading of the kernel that are argued and
  tested, not mechanically proven. Reproduced by `reference/round56.sh`.

## Round 57 (see `round57/REPORT.md`, `round57/DEFINITIONS.md`)

- `networks_up_to_16384_sites_through_a_whole_life_agreed_by_a_second_kernel`:
  182 generated networks of ten topologies planned, carried out, disturbed,
  planned again, stopped, resumed, torn and replayed; 12.2 million entries
  re-executed by the Python kernel without a difference.
- `lower_bounds_on_campaign_time_recomputed_by_a_second_implementation_in_182_networks`:
  schedules take 1.6 to 2.0 times the bound in the median of every size, 3.4
  at worst. This bounds the distance from the optimum, it does not measure it.
- `indexed_kernel_reproduces_all_earlier_rounds`: byte for byte.
- Refuted hypothesis: that nothing stays unresolved up to 1,024 sites. Four
  networks of 16 sites leave 601 pieces; they were proven impossible only
  after scoring.
- Reproduced by `reference/round57.sh`.
