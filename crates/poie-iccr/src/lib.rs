// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Industrial Capability Closure & Recursive Reproduction (ICCR).
//!
//! Gate 1: a typed production hypergraph with AND/OR recipes, co-products,
//! equipment capability gating, wear/health and verified-asset requirements.
//! Gate 2 (initial slice): least-fixed-point structural closure, executable
//! inventory closure, blocked-why evidence and minimal external dependency
//! candidates. Exact Pareto/optimal bootstrap search is a later slice.

pub mod approximation;
pub mod bench;
pub mod bootstrap;
pub mod capacity_exact;
pub mod checkpoint_compat;
pub mod closure;
pub mod critical;
pub mod ecosystem;
pub mod ecosystem_metrics;
pub mod exact_plan;
pub mod executable;
pub mod expansion;
pub mod expansion_future;
pub mod expansion_integration;
pub mod expansion_value;
pub mod external_identity;
pub mod finite_sustainability;
pub mod health_audit;
pub mod induction;
pub mod inductive;
pub mod invariant_certificate;
pub mod legacy_research_checkpoint;
pub mod lifecycle_audit;
pub mod lifecycle_export;
pub mod matrix_invariant;
pub mod midrun_events;
pub mod model;
pub mod model_graph;
pub mod multi_market;
pub mod mutation;
pub mod one_counter;
pub mod price_feedback;
pub mod production_plan;
pub mod properties;
pub mod quality_audit;
pub mod quorum_certificate;
pub mod quorum_protocol;
pub mod recycling;
pub mod report;
pub mod reproduction;
pub mod sampling_gap;
pub mod schedule_equivalence;
pub mod seed_search;
pub mod sustainability;
pub mod sustainability_scope;
pub mod temporal_replan;
pub mod verification;

pub use approximation::{measure_gap, OptimalityGap};
pub use bench::{chain_graph, measure_plan_scale, measure_scale, sweep, PlanScalePoint, ScalePoint};
pub use bootstrap::{
    minimal_bootstraps, BootstrapCandidate, BootstrapError, BootstrapItem, BootstrapSolution, SearchReport,
};
pub use capacity_exact::{solve_capacity_exact, CapacityOutcome, CapacityProblem, CapacityRecipe};
pub use checkpoint_compat::{migrate_checkpoint_envelope, CURRENT_CHECKPOINT_SCHEMA, LEGACY_CHECKPOINT_SCHEMA};
pub use closure::{closure, executable_closure, external_dependencies, ClosureReport, ExecutableReport};
pub use critical::{single_point_failures, CutAnalysis};
pub use ecosystem::{build, classify, EcosystemSpec, Trajectory};
pub use ecosystem_metrics::{
    compare_external_dependencies, planned_external_dependencies, self_reproduction_potential, ExternalDependencyReport,
};
pub use exact_plan::{exact_plan, ExactOutcome, ExactStep};
pub use executable::{executable_bootstraps, ExecutableBootstrapError, ExecutableSearch, ExecutableWitness, Target};
pub use expansion::{measure, net_expansion, CycleMetrics, ExpansionReport, ExpansionVerdict};
pub use expansion_future::{FuturePotential, NetPotential};
pub use expansion_integration::{evaluate_stamping_expansion, model_from_graph, stamping_expansion_proposal};
pub use expansion_value::{
    value_expansion, value_expansion_with_prices, ExpansionInput, ExpansionValuation, ExternalDependencyPrice,
    PriceImpact,
};
pub use external_identity::{hmac_sha256, install_identity_mac, IdentityToken, IdentityVerifier};
pub use finite_sustainability::{
    build_abstraction, reachable_from, sustainable_region, synthesize_policy, Abstraction, Caps, FiniteAction,
    FiniteState,
};
pub use health_audit::{audit_health_samples, HealthAudit};
pub use inductive::{
    conservative_domain, is_inductive, policy, without_recycle, ActionSpec, Counter, CyclePolicy, Effect, Invariant,
};
pub use invariant_certificate::{
    certificate_for, verify_certificate, verify_matrix_certificate, verify_one_counter_certificate,
    InvariantCertificate,
};
pub use legacy_research_checkpoint::{migrate_phase21r_checkpoint, Phase21rLegacyCheckpoint};
pub use lifecycle_audit::{audit_lifecycle, LifecycleEvent, LifecycleEventKind, LifecycleReport};
pub use lifecycle_export::{lifecycle_events_from_native, lifecycle_events_with_scraps};
pub use matrix_invariant::{
    AffineInvariantResult, AffineRecyclingSystem, LinearInvariantResult, MatrixRecyclingSystem,
};
pub use midrun_events::{audit_midrun, MidrunEvent, MidrunKind, MidrunReport, TaskWindow};
pub use model::{AssetOutput, EquipmentInstance, EquipmentType, Hypergraph, Quantity, Recipe, ValidationError};
pub use model_graph::{available_equipment_kinds, graph_from_model};
pub use multi_market::{TwoMarketParams, TwoMarketTrajectory};
pub use one_counter::{BadState, Guard, OneCounterSystem, SafetyResult, Transition};
pub use quality_audit::{audit_quality_samples, QualityAudit, QualitySample};
pub use quorum_certificate::{
    certify_quorum, detect_equivocation, sign_vote, verify_quorum_certificate, verify_vote, QuorumCertificate,
    SignedVote,
};
pub use quorum_protocol::{committed_values, run_leader, AcceptedValue, Acceptor, CommitOutcome, PromiseAck};
pub use recycling::{AssetMaterial, ScrapRecovery};
pub use reproduction::{initial_state, run_cycles, CycleRecord, ReproductionRun, RuntimeState};
pub use sampling_gap::{WearSemantics, WearStep};
pub use schedule_equivalence::{legally_equivalent, ScheduledTask};
pub use sustainability::{analyze, fresh_analysis, CycleCertificate, Invariants, SustainabilityReport};
pub use sustainability_scope::{claim_text, supported_scopes, ScopeLevel, SustainabilityEvidence};
pub use temporal_replan::{run_temporal_plan, EquipmentFailure, TemporalOutcome};
pub use verification::{compare_snapshots, CreatedRecord, Mismatch, NativeSnapshot, OccupancyRecord};
