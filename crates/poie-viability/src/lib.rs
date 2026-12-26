// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Viability & Expansion Contract reference implementation (M6.1, M6.2).
//!
//! This crate implements the *question* and *answer* formats of VEC §2–§3:
//! validated query fields, the six verdict classes with their required
//! attachments, reporting guards that refuse to render `held_on_tested` as
//! safety/robustness or `timeout` as infeasibility, and the reproducible
//! `sampled` / `enumerated` method plans with seed management.
//!
//! Metrics (VEC §4), machine/human reports (§7), the structural/temporal bridge
//! (§3.3) and the set-method exploration (§3.2) are the remaining M6 packages.

pub mod active_gate;
pub mod audit;
pub mod audit_chain_verify;
pub mod belief;
pub mod bridge;
pub mod bundle_audit;
pub mod chain_compare;
pub mod chain_recovery;
pub mod checkpoint_full;
pub mod checkpoint_store;
pub mod clock;
pub mod closure;
pub mod distributed;
pub mod dynamic_attempts;
pub mod dynamic_engine;
pub mod dynamic_graph;
pub mod dynamic_lineage;
pub mod dynamic_persist;
pub mod dynamic_resume;
pub mod energy_decomposition;
pub mod energy_flows_v2;
pub mod energy_generation;
pub mod energy_material_plan;
pub mod engine;
pub mod exactly_once_gate;
pub mod gate_recovery;
pub mod joint_optimize;
pub mod lease_bundle;
pub mod lease_gate;
pub mod mac;
pub mod material_plan;
pub mod method;
pub mod metrics;
pub mod multi_objective;
pub mod native_expansion;
pub mod observer;
pub mod occupancy_v2;
pub mod query;
pub mod quorum_lease;
pub mod recovery_apply;
pub mod report;
pub mod round_bundle;
pub mod round_commit;
pub mod round_journal;
pub mod round_transaction;
pub mod scheduler;
pub mod self_sustain;
pub mod sensitivity;
pub mod site_lease;
pub mod step_ledger;
pub mod strict_runner;
pub mod survival;
pub mod switch_protocol;
pub mod verdict;
pub mod writer_lease;
pub mod writer_lease_expiry;

pub use audit::{check_non_anticipation, AuditError, DecisionRecord};
pub use bridge::{attach_recovery_paths, goal_label, recovery_path, recovery_path_for_goal};
pub use method::{enumerated_plan, sampled_plan, Method, MethodError, SamplePlan, Scenario, SplitMix64};
pub use metrics::{
    aggregate_external_inputs, independence, km_quantile, resilience, summarize_runs, summarize_viability,
    sustainability, viability, ConstraintViolation, IndependenceMetrics, MetricError, RecoveryPath, ResilienceMetrics,
    RunTrace, ServiceViability, SustainabilityClaim, SustainabilityMetrics, TimeSample, UndecidedRun, ViabilitySummary,
};
pub use query::{
    Budget, DisturbanceSet, FixedEvent, InitialState, ModelRef, PolicyClass, Query, QueryError, ServiceLevel,
    StateRelatedRate, TerminalCondition,
};
pub use verdict::{aggregate, check_summary, QueryVerdict, SummaryError, Verdict, VerdictKind};
