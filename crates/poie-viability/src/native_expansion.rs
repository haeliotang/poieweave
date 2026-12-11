// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: net expansion accounting over native canonical runs.
//!
//! Costs and gains are reported separately. A positive verdict requires higher
//! target output with no loss of completed capability work and no increase in
//! raw-material/energy consumption; equipment counts alone never justify it.

use crate::engine::NativeEngineOutcome;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NativeRunMetrics {
    pub completed_tasks: usize,
    pub target_output: f64,
    pub consumed: BTreeMap<String, f64>,
    pub energy_j: f64,
    pub created_equipment: usize,
    pub commissioned_equipment: usize,
    pub repair_events: usize,
    pub scrap_events: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NativeVerdict {
    Positive,
    Zero,
    Negative,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NativeExpansionReport {
    pub baseline: NativeRunMetrics,
    pub expanded: NativeRunMetrics,
    pub output_delta: f64,
    pub completed_task_delta: i64,
    pub consumption_delta: f64,
    pub energy_delta: f64,
    pub equipment_delta: i64,
    pub verdict: NativeVerdict,
    pub reason: String,
}

pub fn summarize_native_run(
    outcome: &NativeEngineOutcome,
    initial_inventory: &BTreeMap<String, f64>,
    target_resource: &str,
) -> NativeRunMetrics {
    let mut consumed = BTreeMap::new();
    for (resource, amount) in initial_inventory {
        let final_amount = outcome.outcome.final_inventory.get(resource).copied().unwrap_or(0.0);
        let used = (amount - final_amount).max(0.0);
        if used > 1e-9 {
            consumed.insert(resource.clone(), used);
        }
    }
    let completed_tasks = outcome
        .outcome
        .trace
        .iter()
        .filter(|entry| entry.kind.starts_with("repair_completed"))
        .map(|entry| entry.plans.len())
        .sum();
    let repair_events = outcome
        .lifecycle_assets
        .iter()
        .filter(|asset| asset.status == poie_ontology::model::AssetStatus::Available)
        .count();
    let scrap_events = outcome
        .lifecycle_assets
        .iter()
        .filter(|asset| asset.status == poie_ontology::model::AssetStatus::Failed)
        .count();
    NativeRunMetrics {
        completed_tasks,
        target_output: outcome.outcome.final_inventory.get(target_resource).copied().unwrap_or(0.0),
        consumed,
        energy_j: outcome.outcome.energy_ledger.process_j,
        created_equipment: outcome.created_assets.len(),
        commissioned_equipment: outcome.commissioned_assets.len(),
        repair_events,
        scrap_events,
    }
}

pub fn compare_native_expansion(baseline: &NativeRunMetrics, expanded: &NativeRunMetrics) -> NativeExpansionReport {
    let output_delta = expanded.target_output - baseline.target_output;
    let completed_task_delta = expanded.completed_tasks as i64 - baseline.completed_tasks as i64;
    let consumption_delta = expanded.consumed.values().sum::<f64>() - baseline.consumed.values().sum::<f64>();
    let energy_delta = expanded.energy_j - baseline.energy_j;
    let equipment_delta = expanded.created_equipment as i64 + expanded.commissioned_equipment as i64
        - baseline.created_equipment as i64
        - baseline.commissioned_equipment as i64;
    let (verdict, reason) = if output_delta < -1e-9 || completed_task_delta < 0 {
        (NativeVerdict::Negative, "lost output or capability work".to_string())
    } else if output_delta.abs() <= 1e-9 {
        (NativeVerdict::Zero, "no additional executable output".to_string())
    } else if consumption_delta <= 1e-9 && energy_delta <= 1e-9 {
        (NativeVerdict::Positive, "additional output with no raw-material/energy increase".to_string())
    } else {
        (NativeVerdict::Zero, "additional output paid by increased consumption".to_string())
    };
    NativeExpansionReport {
        baseline: baseline.clone(),
        expanded: expanded.clone(),
        output_delta,
        completed_task_delta,
        consumption_delta,
        energy_delta,
        equipment_delta,
        verdict,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(output: f64, consumed: f64, equipment: usize) -> NativeRunMetrics {
        NativeRunMetrics {
            completed_tasks: 2,
            target_output: output,
            consumed: BTreeMap::from([("ore".to_string(), consumed)]),
            energy_j: 0.0,
            created_equipment: equipment,
            commissioned_equipment: 0,
            repair_events: 0,
            scrap_events: 0,
        }
    }

    #[test]
    fn equipment_count_alone_is_zero() {
        let report = compare_native_expansion(&metrics(1.0, 2.0, 0), &metrics(1.0, 2.0, 3));
        assert_eq!(report.verdict, NativeVerdict::Zero);
        assert_eq!(report.equipment_delta, 3);
    }

    #[test]
    fn more_output_same_consumption_is_positive() {
        let report = compare_native_expansion(&metrics(0.0, 2.0, 0), &metrics(1.0, 2.0, 1));
        assert_eq!(report.verdict, NativeVerdict::Positive);
    }

    #[test]
    fn more_output_with_more_consumption_is_not_positive() {
        let report = compare_native_expansion(&metrics(0.0, 2.0, 0), &metrics(1.0, 4.0, 1));
        assert_eq!(report.verdict, NativeVerdict::Zero);
    }

    #[test]
    fn lost_output_is_negative() {
        let report = compare_native_expansion(&metrics(1.0, 2.0, 0), &metrics(0.0, 2.0, 1));
        assert_eq!(report.verdict, NativeVerdict::Negative);
    }
}
