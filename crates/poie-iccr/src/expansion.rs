// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5 slice: net industrial expansion accounting.
//!
//! The classification is deliberately conservative: equipment counts never
//! count as capability; a claimed positive expansion must increase maintained
//! capability-cycles without lowering service, final inventory or adding
//! external dependencies. Costs are reported as separate components.

use crate::model::Hypergraph;
use crate::reproduction::{initial_state, run_cycles, RuntimeState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CycleMetrics {
    pub capability_cycles: u64,
    pub service_cycles: u64,
    pub equipment_count: usize,
    pub final_inventory: BTreeMap<String, f64>,
    pub consumed: BTreeMap<String, f64>,
    pub maintenance: f64,
    pub capabilities_final: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpansionVerdict {
    Positive,
    Zero,
    Negative,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpansionReport {
    pub baseline: CycleMetrics,
    pub expanded: CycleMetrics,
    pub capability_cycles_delta: i64,
    pub lost_capabilities: BTreeSet<String>,
    pub gained_capabilities: BTreeSet<String>,
    pub equipment_delta: i64,
    pub inventory_delta: f64,
    /// Per-resource inventory change (expanded - baseline); unlike the legacy
    /// scalar `inventory_delta` this is unit-safe and drives the verdict.
    pub resource_deltas: BTreeMap<String, f64>,
    pub consumed_delta: f64,
    pub maintenance_delta: f64,
    pub verdict: ExpansionVerdict,
}

fn capabilities(graph: &Hypergraph, state: &RuntimeState) -> BTreeSet<String> {
    let mut capabilities = BTreeSet::new();
    for instance in &state.equipment {
        if !instance.verified {
            continue;
        }
        let Some(kind) = graph.equipment_types.get(&instance.kind) else { continue };
        if instance.health + 1e-9 >= kind.min_health {
            capabilities.extend(kind.capabilities.iter().cloned());
        }
    }
    capabilities
}

fn health_total(state: &RuntimeState) -> f64 {
    state.equipment.iter().map(|item| item.health).sum()
}

pub fn measure(graph: &Hypergraph, cycles: u32, max_firings: u32, required: &BTreeSet<String>) -> CycleMetrics {
    let start = initial_state(graph);
    let run = run_cycles(graph, &start, cycles, max_firings);
    let state = &run.final_state;
    let capabilities_final = capabilities(graph, state);
    let maintained = required.intersection(&capabilities_final).count() as u64;
    let service_cycles = run
        .cycles
        .iter()
        .filter(|record| {
            let mut live = BTreeSet::new();
            for instance in &record.equipment_after {
                if !instance.verified {
                    continue;
                }
                let Some(kind) = graph.equipment_types.get(&instance.kind) else { continue };
                if instance.health + 1e-9 >= kind.min_health {
                    live.extend(kind.capabilities.iter().cloned());
                }
            }
            required.is_subset(&live)
        })
        .count() as u64;
    let mut consumed = BTreeMap::new();
    for (resource, amount) in &start.inventory {
        let final_amount = state.inventory.get(resource).copied().unwrap_or(0.0);
        let used = (amount - final_amount).max(0.0);
        if used > 1e-9 {
            consumed.insert(resource.clone(), used);
        }
    }
    CycleMetrics {
        capability_cycles: maintained * run.cycles.len() as u64,
        service_cycles,
        equipment_count: state.equipment.len(),
        final_inventory: state.inventory.clone(),
        consumed,
        maintenance: (health_total(&start) - health_total(state)).max(0.0),
        capabilities_final,
    }
}

pub fn net_expansion(
    baseline: &Hypergraph,
    expanded: &Hypergraph,
    cycles: u32,
    max_firings: u32,
    required: &BTreeSet<String>,
) -> ExpansionReport {
    let baseline_metrics = measure(baseline, cycles, max_firings, required);
    let expanded_metrics = measure(expanded, cycles, max_firings, required);
    let capability_cycles_delta = expanded_metrics.capability_cycles as i64 - baseline_metrics.capability_cycles as i64;
    let lost_capabilities: BTreeSet<String> =
        baseline_metrics.capabilities_final.difference(&expanded_metrics.capabilities_final).cloned().collect();
    let gained_capabilities: BTreeSet<String> =
        expanded_metrics.capabilities_final.difference(&baseline_metrics.capabilities_final).cloned().collect();
    let equipment_delta = expanded_metrics.equipment_count as i64 - baseline_metrics.equipment_count as i64;
    let inventory_delta = total_inventory_from(&expanded_metrics) - total_inventory_from(&baseline_metrics);
    let mut resource_deltas: BTreeMap<String, f64> = BTreeMap::new();
    for (resource, baseline_amount) in &baseline_metrics.final_inventory {
        let expanded_amount = expanded_metrics.final_inventory.get(resource).copied().unwrap_or(0.0);
        resource_deltas.insert(resource.clone(), expanded_amount - baseline_amount);
    }
    for (resource, expanded_amount) in &expanded_metrics.final_inventory {
        if !baseline_metrics.final_inventory.contains_key(resource) {
            resource_deltas.insert(resource.clone(), *expanded_amount);
        }
    }
    let consumed_delta =
        expanded_metrics.consumed.values().sum::<f64>() - baseline_metrics.consumed.values().sum::<f64>();
    let maintenance_delta = expanded_metrics.maintenance - baseline_metrics.maintenance;
    let service_not_lower = expanded_metrics.service_cycles >= baseline_metrics.service_cycles;
    // Do not add quantities of different resources/units into a scalar verdict.
    // Positive requires every resource non-decreasing, no extra consumption or
    // maintenance burden, and positive capability-cycle delta.
    let any_resource_declined = resource_deltas.values().any(|delta| *delta < -1e-9);
    let extra_burden = consumed_delta > 1e-9 || maintenance_delta > 1e-9;
    let verdict = if capability_cycles_delta < 0
        || !lost_capabilities.is_empty()
        || !service_not_lower
        || any_resource_declined
    {
        ExpansionVerdict::Negative
    } else if capability_cycles_delta == 0 && gained_capabilities.is_empty() {
        ExpansionVerdict::Zero
    } else if capability_cycles_delta > 0 && service_not_lower && !extra_burden {
        ExpansionVerdict::Positive
    } else {
        ExpansionVerdict::Zero
    };
    ExpansionReport {
        baseline: baseline_metrics,
        expanded: expanded_metrics,
        capability_cycles_delta,
        lost_capabilities,
        gained_capabilities,
        equipment_delta,
        inventory_delta,
        resource_deltas,
        consumed_delta,
        maintenance_delta,
        verdict,
    }
}

fn total_inventory_from(metrics: &CycleMetrics) -> f64 {
    metrics.final_inventory.values().sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EquipmentInstance, EquipmentType, Quantity, Recipe};

    fn press() -> EquipmentType {
        EquipmentType {
            id: "press".into(),
            capabilities: BTreeSet::from(["stamp".into()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.1,
        }
    }

    fn recipe(id: &str, inputs: &[(&str, f64)], outputs: &[(&str, f64)]) -> Recipe {
        Recipe {
            id: id.into(),
            inputs: inputs
                .iter()
                .map(|(resource, amount)| Quantity { resource: resource.to_string(), amount: *amount })
                .collect(),
            outputs: outputs
                .iter()
                .map(|(resource, amount)| Quantity { resource: resource.to_string(), amount: *amount })
                .collect(),
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        }
    }

    fn base_graph() -> Hypergraph {
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "part".into()]),
            equipment_types: BTreeMap::from([("press".into(), press())]),
            equipment: vec![EquipmentInstance { id: "p1".into(), kind: "press".into(), health: 1.0, verified: true }],
            recipes: vec![{
                let mut make = recipe("make-part", &[("ore", 1.0)], &[("part", 1.0)]);
                make.requires_capabilities = BTreeSet::from(["stamp".into()]);
                make
            }],
            initial_inventory: BTreeMap::from([("ore".into(), 10.0)]),
        }
    }

    #[test]
    fn identical_networks_are_zero_expansion() {
        let graph = base_graph();
        let report = net_expansion(&graph, &graph, 3, 4, &BTreeSet::from(["stamp".into()]));
        assert_eq!(report.verdict, ExpansionVerdict::Zero);
        assert_eq!(report.capability_cycles_delta, 0);
    }

    #[test]
    fn extra_equipment_without_new_capability_is_not_positive() {
        let baseline = base_graph();
        let mut expanded = base_graph();
        expanded.equipment.push(EquipmentInstance {
            id: "p2".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        });
        let report = net_expansion(&baseline, &expanded, 3, 4, &BTreeSet::from(["stamp".into()]));
        assert_eq!(report.verdict, ExpansionVerdict::Zero);
        assert_eq!(report.equipment_delta, 1);
        assert_eq!(report.capability_cycles_delta, 0);
    }

    #[test]
    fn lost_capability_is_negative_regardless_of_equipment_count() {
        let mut baseline = base_graph();
        for kind in baseline.equipment_types.values_mut() {
            kind.wear_per_use = 0.0;
        }
        let mut expanded = base_graph();
        for kind in expanded.equipment_types.values_mut() {
            kind.wear_per_use = 0.0;
            kind.capabilities.clear();
        }
        let report = net_expansion(&baseline, &expanded, 3, 4, &BTreeSet::from(["stamp".into()]));
        assert_eq!(report.verdict, ExpansionVerdict::Negative);
        assert!(!report.lost_capabilities.is_empty());
    }

    #[test]
    fn inventory_drawdown_blocks_positive_claim() {
        let baseline = base_graph();
        let mut expanded = base_graph();
        expanded.recipes.push(recipe("consume-extra", &[("ore", 2.0)], &[("part", 1.0)]));
        let report = net_expansion(&baseline, &expanded, 2, 4, &BTreeSet::from(["stamp".into()]));
        assert_ne!(report.verdict, ExpansionVerdict::Positive);
    }

    #[test]
    fn free_extra_press_is_not_positive_without_construction_accounting() {
        let mut baseline = base_graph();
        baseline.initial_inventory = BTreeMap::from([("ore".into(), 10.0)]);
        baseline.equipment[0].health = 0.3;
        for kind in baseline.equipment_types.values_mut() {
            kind.wear_per_use = 0.1;
            kind.min_health = 0.2;
        }
        let mut expanded = baseline.clone();
        expanded.equipment.push(EquipmentInstance {
            id: "p2".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        });
        let report = net_expansion(&baseline, &expanded, 2, 2, &BTreeSet::from(["stamp".into()]));
        // A full extra press injected for free is not evidence of positive
        // expansion; construction/maintenance cost accounting is required.
        assert_ne!(report.verdict, ExpansionVerdict::Positive, "{report:?}");
        assert!(report.capability_cycles_delta > 0);
        assert!(report.lost_capabilities.is_empty());
    }
}
