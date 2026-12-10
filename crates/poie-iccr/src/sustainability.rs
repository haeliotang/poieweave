// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: finite-horizon maintenance vs sustainability certificates.
//!
//! A repeated runtime state under a fixed policy is a *sufficient* cycle
//! certificate for sustainability within this finite model. It is not a
//! complete decision procedure for infinite behavior.

use crate::model::Hypergraph;
use crate::reproduction::{initial_state, run_cycles, RuntimeState};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invariants {
    pub required_capabilities: BTreeSet<String>,
    pub min_inventory: BTreeMap<String, f64>,
    pub min_health: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CycleCertificate {
    pub start_cycle: u32,
    pub period: u32,
    pub state_signature: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SustainabilityReport {
    pub cycles_run: u32,
    pub cycle_certificate: Option<CycleCertificate>,
    pub invariants_hold: bool,
    pub inventory_exhausted: bool,
    pub capability_degraded: bool,
    pub max_depth_without_repeat: u32,
}

fn signature(graph: &Hypergraph, state: &RuntimeState) -> String {
    let mut inventory: Vec<(String, i64)> = state
        .inventory
        .iter()
        .map(|(resource, amount)| (resource.clone(), (amount * 1000.0).round() as i64))
        .filter(|(_, amount)| *amount != 0)
        .collect();
    inventory.sort();
    let mut equipment: Vec<(String, String, i64, bool)> = state
        .equipment
        .iter()
        .map(|item| (item.id.clone(), item.kind.clone(), (item.health * 1000.0).round() as i64, item.verified))
        .collect();
    equipment.sort();
    let mut capabilities: Vec<String> = state_capabilities(graph, state);
    capabilities.sort();
    format!("{inventory:?}|{equipment:?}|{capabilities:?}")
}

fn state_capabilities(graph: &Hypergraph, state: &RuntimeState) -> Vec<String> {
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
    capabilities.into_iter().collect()
}

pub fn analyze(
    graph: &Hypergraph,
    start: &RuntimeState,
    cycles: u32,
    max_firings: u32,
    invariants: &Invariants,
) -> SustainabilityReport {
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut state = start.clone();
    let mut certificate = None;
    let mut invariants_hold = true;
    let mut capability_degraded = false;
    let mut max_depth_without_repeat = 0u32;
    for cycle in 1..=cycles {
        let run = run_cycles(graph, &state, 1, max_firings);
        state = run.final_state;
        let signature = signature(graph, &state);
        let capabilities = state_capabilities(graph, &state);
        if !invariants.required_capabilities.is_subset(&capabilities.iter().cloned().collect()) {
            invariants_hold = false;
            capability_degraded = true;
        }
        for (resource, minimum) in &invariants.min_inventory {
            if state.inventory.get(resource).copied().unwrap_or(0.0) + 1e-9 < *minimum {
                invariants_hold = false;
            }
        }
        if state.equipment.iter().any(|item| item.verified && item.health + 1e-9 < invariants.min_health) {
            invariants_hold = false;
            capability_degraded = true;
        }
        if let Some(start_cycle) = seen.get(&signature) {
            certificate = Some(CycleCertificate {
                start_cycle: *start_cycle,
                period: cycle - *start_cycle,
                state_signature: signature,
            });
            break;
        }
        seen.insert(signature, cycle);
        max_depth_without_repeat = cycle;
    }
    let exhausted = invariants.min_inventory.keys().any(|resource| {
        state.inventory.get(resource).copied().unwrap_or(0.0) + 1e-9 < *invariants.min_inventory.get(resource).unwrap()
    });
    SustainabilityReport {
        cycles_run: state.cycle,
        cycle_certificate: certificate,
        invariants_hold,
        inventory_exhausted: exhausted,
        capability_degraded,
        max_depth_without_repeat,
    }
}

pub fn fresh_analysis(
    graph: &Hypergraph,
    cycles: u32,
    max_firings: u32,
    invariants: &Invariants,
) -> SustainabilityReport {
    analyze(graph, &initial_state(graph), cycles, max_firings, invariants)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EquipmentInstance, EquipmentType, Quantity, Recipe};
    use crate::reproduction::initial_state;
    use std::collections::{BTreeMap, BTreeSet};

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

    fn invariants(required: &[&str], min_health: f64) -> Invariants {
        Invariants {
            required_capabilities: required.iter().map(|value| value.to_string()).collect(),
            min_inventory: BTreeMap::from([("energy".to_string(), 1.0)]),
            min_health,
        }
    }

    #[test]
    fn circular_recycling_reaches_periodic_energy_floor() {
        let mut make = recipe("make-steel", &[("ore", 1.0), ("energy", 1.0)], &[("steel", 1.0), ("slag", 1.0)]);
        make.requires_capabilities = BTreeSet::from(["smelt".into()]);
        let mut use_steel = recipe("use-steel", &[("steel", 1.0)], &[("slag", 1.0)]);
        use_steel.requires_capabilities = BTreeSet::from(["forge".into()]);
        let recycle = recipe("recycle", &[("slag", 1.0), ("energy", 1.0)], &[("ore", 1.0)]);
        let types = BTreeMap::from([
            (
                "smelter".to_string(),
                EquipmentType {
                    id: "smelter".into(),
                    capabilities: BTreeSet::from(["smelt".into()]),
                    initial_health: 1.0,
                    min_health: 0.0,
                    wear_per_use: 0.0,
                },
            ),
            (
                "forge".to_string(),
                EquipmentType {
                    id: "forge".into(),
                    capabilities: BTreeSet::from(["forge".into()]),
                    initial_health: 1.0,
                    min_health: 0.0,
                    wear_per_use: 0.0,
                },
            ),
        ]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "slag".into(), "energy".into()]),
            equipment_types: types,
            equipment: vec![
                EquipmentInstance { id: "s1".into(), kind: "smelter".into(), health: 1.0, verified: true },
                EquipmentInstance { id: "f1".into(), kind: "forge".into(), health: 1.0, verified: true },
            ],
            recipes: vec![make, use_steel, recycle],
            initial_inventory: BTreeMap::from([("ore".into(), 2.0), ("energy".into(), 6.0)]),
        };
        let report = analyze(&graph, &initial_state(&graph), 20, 16, &invariants(&[], 0.0));
        assert!(report.cycle_certificate.is_some());
        assert!(!report.capability_degraded);
    }

    #[test]
    fn wear_degrades_required_capability() {
        let mut make = recipe("make", &[], &[("part", 1.0)]);
        make.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.3,
                },
            )]),
            equipment: vec![EquipmentInstance { id: "p1".into(), kind: "press".into(), health: 1.0, verified: true }],
            recipes: vec![make],
            initial_inventory: BTreeMap::new(),
        };
        let report = analyze(&graph, &initial_state(&graph), 6, 2, &invariants(&["stamp"], 0.2));
        assert!(report.capability_degraded);
        assert!(!report.invariants_hold);
    }

    #[test]
    fn finite_unused_resource_reports_no_repeat_before_bound() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![recipe("make", &[("ore", 1.0)], &[("steel", 1.0)])],
            initial_inventory: BTreeMap::from([("ore".into(), 10.0)]),
        };
        let report = analyze(&graph, &initial_state(&graph), 3, 4, &invariants(&[], 0.0));
        assert!(report.cycle_certificate.is_none());
        assert_eq!(report.max_depth_without_repeat, 3);
    }

    #[test]
    fn energy_floor_violation_is_reported() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["energy".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![recipe("burn", &[("energy", 1.0)], &[])],
            initial_inventory: BTreeMap::from([("energy".into(), 2.0)]),
        };
        // Recipe with empty outputs is structurally invalid, but runtime still
        // burns energy; the analysis must report the invariant violation.
        let report = analyze(&graph, &initial_state(&graph), 5, 2, &invariants(&[], 0.0));
        assert!(report.inventory_exhausted);
        assert!(!report.invariants_hold);
    }
}
