// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 7 slice: parameterized virtual industrial ecosystem. The generator is
//! user-configurable (node count, initial energy/ore, recycling, wear, net-zero
//! maintenance loop) and never hard-codes a single scenario.

use crate::model::{EquipmentInstance, EquipmentType, Hypergraph, Quantity, Recipe};
use crate::reproduction::{fail_equipment, initial_state, run_cycles, run_with_recovery};
use crate::sustainability::{analyze, Invariants};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EcosystemSpec {
    pub nodes: usize,
    pub seed: u64,
    pub initial_ore: f64,
    pub initial_energy: f64,
    pub energy_per_step: f64,
    pub recycle: bool,
    pub wear_per_use: f64,
    pub sustain_loop: bool,
    #[serde(default)]
    pub transport: bool,
    #[serde(default)]
    pub repair: bool,
}

impl Default for EcosystemSpec {
    fn default() -> Self {
        Self {
            nodes: 16,
            seed: 1,
            initial_ore: 4.0,
            initial_energy: 32.0,
            energy_per_step: 1.0,
            recycle: false,
            wear_per_use: 0.0,
            sustain_loop: false,
            transport: false,
            repair: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trajectory {
    Stable,
    Degenerate,
    Collapse,
    Recovering,
}

fn lcg(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *state
}

/// Builds energy/material/part/tooling/recycling layers over a chain. Each node
/// is one processing recipe; every third node consumes an extra tooling input so
/// the graph is not a pure chain.
pub fn build(spec: &EcosystemSpec) -> Hypergraph {
    let mut rng = spec.seed.max(1);
    let mut resources = BTreeSet::from(["energy".to_string(), "ore".to_string(), "tooling".to_string()]);
    let mut recipes = Vec::new();
    let mut previous = "ore".to_string();
    for index in 0..spec.nodes {
        let next = format!("part{}", index / 3);
        resources.insert(next.clone());
        let mut inputs = vec![Quantity { resource: previous.clone(), amount: 1.0 }];
        if spec.energy_per_step > 0.0 {
            inputs.push(Quantity { resource: "energy".into(), amount: spec.energy_per_step });
        }
        if index % 3 == 2 {
            inputs.push(Quantity { resource: "tooling".into(), amount: 0.5 });
        }
        let jitter = (lcg(&mut rng) % 3) as f64 * 0.001;
        recipes.push(Recipe {
            id: format!("process-{index}"),
            inputs,
            outputs: vec![Quantity { resource: next.clone(), amount: 1.0 + jitter }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::from(["make".to_string()]),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        });
        previous = next;
    }
    if spec.recycle {
        recipes.push(Recipe {
            id: "recycle".into(),
            inputs: vec![Quantity { resource: "part0".into(), amount: 0.1 }],
            outputs: vec![Quantity { resource: "ore".into(), amount: 0.1 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        });
    }
    if spec.sustain_loop {
        recipes.push(Recipe {
            id: "maintenance-loop".into(),
            inputs: vec![Quantity { resource: "energy".into(), amount: 1.0 }],
            outputs: vec![Quantity { resource: "energy".into(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::from(["make".to_string()]),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        });
    }
    if spec.transport {
        resources.insert("transport".to_string());
        recipes.push(Recipe {
            id: "transport-service".into(),
            inputs: vec![
                Quantity { resource: "part0".into(), amount: 1.0 },
                Quantity { resource: "energy".into(), amount: 0.5 },
            ],
            outputs: vec![Quantity { resource: "part0".into(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::from(["make".to_string()]),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        });
    }
    if spec.repair {
        resources.insert("spares".to_string());
        recipes.push(Recipe {
            id: "repair-machine".into(),
            inputs: vec![
                Quantity { resource: "spares".into(), amount: 1.0 },
                Quantity { resource: "energy".into(), amount: 1.0 },
            ],
            outputs: vec![],
            outputs_equipment: vec![crate::model::AssetOutput {
                kind: "machine".into(),
                count: 1,
                verified_on_completion: true,
            }],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        });
    }
    let machine = EquipmentType {
        id: "machine".into(),
        capabilities: BTreeSet::from(["make".to_string()]),
        initial_health: 1.0,
        min_health: 0.2,
        wear_per_use: spec.wear_per_use,
    };
    Hypergraph {
        resources,
        equipment_types: BTreeMap::from([("machine".to_string(), machine)]),
        equipment: vec![EquipmentInstance { id: "m1".into(), kind: "machine".into(), health: 1.0, verified: true }],
        recipes,
        initial_inventory: BTreeMap::from([
            ("ore".to_string(), spec.initial_ore),
            ("energy".to_string(), spec.initial_energy),
            ("tooling".to_string(), spec.initial_ore.max(1.0)),
            ("spares".to_string(), if spec.repair { spec.initial_ore.max(1.0) } else { 0.0 }),
            ("transport".to_string(), if spec.transport { 1.0 } else { 0.0 }),
        ]),
    }
}

fn capabilities(graph: &Hypergraph, state: &crate::reproduction::RuntimeState) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for instance in &state.equipment {
        if !instance.verified {
            continue;
        }
        if let Some(kind) = graph.equipment_types.get(&instance.kind) {
            if instance.health + 1e-9 >= kind.min_health {
                out.extend(kind.capabilities.iter().cloned());
            }
        }
    }
    out
}

/// Seeded stochastic failure simulation with the deterministic recovery policy.
/// Failures are injected after each cycle; the next cycle's recovery phase may
/// replace them through verified-equipment recipes.
pub fn classify_with_failures(
    graph: &Hypergraph,
    cycles: u32,
    max_firings: u32,
    seed: u64,
    failure_prob: f64,
) -> Trajectory {
    let mut rng = seed.max(1);
    let required = BTreeSet::from(["make".to_string()]);
    let mut state = initial_state(graph);
    let mut recovered = false;
    for _ in 0..cycles {
        let (run, events) = run_with_recovery(graph, &state, 1, max_firings, &required);
        state = run.final_state;
        if !events.is_empty() {
            recovered = true;
        }
        let ids: Vec<String> = state.equipment.iter().map(|instance| instance.id.clone()).collect();
        for id in ids {
            let roll = (lcg(&mut rng) % 10_000) as f64 / 10_000.0;
            if roll < failure_prob {
                fail_equipment(&mut state, &id);
            }
        }
    }
    if recovered {
        Trajectory::Recovering
    } else if capabilities(graph, &state).contains("make") {
        Trajectory::Stable
    } else {
        Trajectory::Collapse
    }
}

pub fn classify(graph: &Hypergraph, cycles: u32, max_firings: u32) -> Trajectory {
    let invariants = Invariants {
        required_capabilities: BTreeSet::from(["make".to_string()]),
        min_inventory: BTreeMap::from([("energy".to_string(), 1.0)]),
        min_health: 0.2,
    };
    let report = analyze(graph, &initial_state(graph), cycles, max_firings, &invariants);
    if report.capability_degraded {
        let mut state = initial_state(graph);
        let mut lost = false;
        let mut recovered = false;
        for _ in 0..cycles {
            let run = run_cycles(graph, &state, 1, max_firings);
            state = run.final_state;
            let live = capabilities(graph, &state).contains("make");
            if !live {
                lost = true;
            } else if lost {
                recovered = true;
            }
        }
        return if recovered {
            Trajectory::Recovering
        } else if report.inventory_exhausted {
            Trajectory::Collapse
        } else {
            Trajectory::Degenerate
        };
    }
    if report.cycle_certificate.is_some() && report.invariants_hold {
        Trajectory::Stable
    } else {
        Trajectory::Degenerate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_is_deterministic_and_typed() {
        let spec = EcosystemSpec { nodes: 32, seed: 7, recycle: true, ..Default::default() };
        let left = build(&spec);
        let right = build(&spec);
        assert_eq!(serde_json::to_string(&left).unwrap(), serde_json::to_string(&right).unwrap());
        assert!(left.resources.contains("energy"));
        assert!(left.resources.contains("ore"));
        assert!(left.resources.contains("tooling"));
        assert!(left.recipes.iter().any(|recipe| recipe.id == "recycle"));
        assert!(left.resources.iter().any(|resource| resource.starts_with("part")));
        left.validate().unwrap();
    }

    #[test]
    fn maintenance_loop_is_stable_with_net_zero_recipe() {
        let spec = EcosystemSpec {
            nodes: 4,
            initial_energy: 8.0,
            sustain_loop: true,
            energy_per_step: 0.0,
            ..Default::default()
        };
        assert_eq!(classify(&build(&spec), 6, 4), Trajectory::Stable);
    }

    #[test]
    fn finite_energy_without_sustain_is_not_stable() {
        let spec = EcosystemSpec { nodes: 4, initial_energy: 2.0, energy_per_step: 1.0, ..Default::default() };
        assert_ne!(classify(&build(&spec), 6, 4), Trajectory::Stable);
    }

    #[test]
    fn wear_can_degrade_trajectory() {
        let spec = EcosystemSpec {
            nodes: 4,
            initial_energy: 8.0,
            wear_per_use: 0.4,
            energy_per_step: 0.0,
            ..Default::default()
        };
        assert_ne!(classify(&build(&spec), 6, 4), Trajectory::Stable);
    }

    #[test]
    fn transport_and_repair_layers_are_parameterized() {
        let spec = EcosystemSpec { nodes: 8, transport: true, repair: true, ..Default::default() };
        let graph = build(&spec);
        assert!(graph.resources.contains("transport"));
        assert!(graph.resources.contains("spares"));
        assert!(graph.recipes.iter().any(|recipe| recipe.id == "transport-service"));
        assert!(graph.recipes.iter().any(|recipe| recipe.id == "repair-machine"));
        graph.validate().unwrap();
    }

    #[test]
    fn stochastic_failures_are_seeded_and_recoverable() {
        let spec = EcosystemSpec {
            nodes: 4,
            sustain_loop: true,
            repair: true,
            energy_per_step: 0.0,
            initial_energy: 16.0,
            ..Default::default()
        };
        let graph = build(&spec);
        let steady = classify_with_failures(&graph, 6, 4, 7, 0.0);
        assert_eq!(steady, Trajectory::Stable);
        let failing = classify_with_failures(&graph, 6, 4, 7, 1.0);
        assert_eq!(failing, Trajectory::Recovering);
    }
}
