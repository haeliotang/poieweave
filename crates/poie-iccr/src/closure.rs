// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Structural and executable closure (Gate 2 initial slice).
//!
//! Structural closure is a least fixed point over producible resources and
//! equipment kinds. It deliberately over-approximates executable closure: a
//! recipe is structurally enabled when its required capabilities and equipment
//! are present and every material input is either in the initial inventory or
//! structurally producible. Amounts, time and capacity are then checked by the
//! executable closure. Cycles without bootstrap support never enter the least
//! fixed point, so they cannot fabricate capability.

use crate::model::{Hypergraph, Recipe};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClosureReport {
    pub capabilities: BTreeSet<String>,
    pub producible_resources: BTreeSet<String>,
    pub producible_equipment: BTreeSet<String>,
    /// Recipes that never became enabled, with the missing preconditions at the
    /// final fixed point.
    pub blocked: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExecutableReport {
    pub produced: BTreeMap<String, f64>,
    pub applied: Vec<String>,
    pub blocked: Vec<String>,
    pub iterations: u32,
}

fn structurally_possible(recipe: &Recipe, resources: &BTreeSet<String>, equipment: &BTreeSet<String>) -> bool {
    recipe.requires_equipment.iter().all(|kind| equipment.contains(kind))
        && recipe.inputs.iter().all(|input| resources.contains(&input.resource))
}

pub fn closure(graph: &Hypergraph) -> ClosureReport {
    let capabilities = graph.capability_set();
    let mut resources: BTreeSet<String> = graph.initial_inventory.keys().cloned().collect();
    let mut equipment: BTreeSet<String> = graph
        .equipment
        .iter()
        .filter(|item| graph.equipment_available(&item.kind))
        .map(|item| item.kind.clone())
        .collect();
    loop {
        let mut changed = false;
        for recipe in &graph.recipes {
            if !structurally_possible(recipe, &resources, &equipment) {
                continue;
            }
            if !recipe.requires_capabilities.is_subset(&capabilities) {
                continue;
            }
            for output in &recipe.outputs {
                changed |= resources.insert(output.resource.clone());
            }
            for output in &recipe.waste {
                changed |= resources.insert(output.resource.clone());
            }
            for output in &recipe.outputs_equipment {
                changed |= equipment.insert(output.kind.clone());
            }
        }
        if !changed {
            break;
        }
    }
    let mut blocked = BTreeMap::new();
    for recipe in &graph.recipes {
        if !structurally_possible(recipe, &resources, &equipment) {
            let mut missing = Vec::new();
            for input in &recipe.inputs {
                if !resources.contains(&input.resource) {
                    missing.push(format!("resource:{}", input.resource));
                }
            }
            for kind in &recipe.requires_equipment {
                if !equipment.contains(kind) {
                    missing.push(format!("equipment:{kind}"));
                }
            }
            for capability in &recipe.requires_capabilities {
                if !capabilities.contains(capability) {
                    missing.push(format!("capability:{capability}"));
                }
            }
            blocked.insert(recipe.id.clone(), missing);
        }
    }
    ClosureReport { capabilities, producible_resources: resources, producible_equipment: equipment, blocked }
}

/// Greedy executable closure over inventory amounts for `max_iterations`.
/// This is a feasible-witness producer, not an optimizer.
pub fn executable_closure(graph: &Hypergraph, max_iterations: u32) -> ExecutableReport {
    let capabilities = graph.capability_set();
    let mut inventory = graph.initial_inventory.clone();
    let mut applied = Vec::new();
    let mut iterations = 0;
    loop {
        iterations += 1;
        if iterations > max_iterations {
            break;
        }
        let mut progressed = false;
        for recipe in &graph.recipes {
            if !recipe.requires_capabilities.is_subset(&capabilities) {
                continue;
            }
            if !recipe.requires_equipment.iter().all(|kind| graph.equipment_available(kind)) {
                continue;
            }
            let can_apply = recipe
                .inputs
                .iter()
                .all(|input| inventory.get(&input.resource).copied().unwrap_or(0.0) + 1e-9 >= input.amount);
            if !can_apply {
                continue;
            }
            for input in &recipe.inputs {
                *inventory.entry(input.resource.clone()).or_insert(0.0) -= input.amount;
            }
            for output in recipe.outputs.iter().chain(recipe.waste.iter()) {
                *inventory.entry(output.resource.clone()).or_insert(0.0) += output.amount;
            }
            applied.push(recipe.id.clone());
            progressed = true;
        }
        if !progressed {
            break;
        }
    }
    let produced: BTreeMap<String, f64> = inventory
        .into_iter()
        .filter(|(resource, amount)| *amount > 0.0 && !graph.initial_inventory.contains_key(resource))
        .collect();
    let blocked =
        graph.recipes.iter().filter(|recipe| !applied.contains(&recipe.id)).map(|recipe| recipe.id.clone()).collect();
    ExecutableReport { produced, applied, blocked, iterations }
}

/// Resources needed from outside because no recipe can produce them from the
/// structurally reachable set. This is a candidate set, not yet a minimal set.
pub fn external_dependencies(graph: &Hypergraph) -> BTreeSet<String> {
    let report = closure(graph);
    let produced: BTreeSet<String> =
        graph.recipes.iter().flat_map(|recipe| recipe.outputs.iter().map(|output| output.resource.clone())).collect();
    let mut dependencies = BTreeSet::new();
    for recipe in &graph.recipes {
        if !report.blocked.contains_key(&recipe.id) {
            continue;
        }
        for input in &recipe.inputs {
            if !produced.contains(&input.resource) && !graph.initial_inventory.contains_key(&input.resource) {
                dependencies.insert(input.resource.clone());
            }
        }
    }
    dependencies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AssetOutput, EquipmentInstance, EquipmentType, Quantity, Recipe};
    use std::collections::BTreeSet;

    fn graph(
        resources: &[&str],
        inventory: &[(&str, f64)],
        recipes: Vec<Recipe>,
        equipment: Vec<EquipmentInstance>,
        types: Vec<EquipmentType>,
    ) -> Hypergraph {
        Hypergraph {
            resources: resources.iter().map(|value| value.to_string()).collect(),
            equipment_types: types.into_iter().map(|kind| (kind.id.clone(), kind)).collect(),
            equipment,
            recipes,
            initial_inventory: inventory.iter().map(|(key, value)| (key.to_string(), *value)).collect(),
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

    #[test]
    fn and_or_structural_closure() {
        let graph = graph(
            &["a", "c", "d"],
            &[("a", 1.0), ("c", 1.0)],
            vec![
                recipe("make-b", &[("a", 1.0)], &[("b", 1.0)]),
                recipe("make-d", &[("b", 1.0), ("c", 1.0)], &[("d", 1.0)]),
            ],
            vec![],
            vec![],
        );
        let report = closure(&graph);
        assert!(report.producible_resources.contains("d"));
        assert!(report.blocked.is_empty());
    }

    #[test]
    fn deadlock_cycle_without_bootstrap_is_blocked() {
        let graph = graph(
            &["a", "b"],
            &[],
            vec![recipe("a-from-b", &[("b", 1.0)], &[("a", 1.0)]), recipe("b-from-a", &[("a", 1.0)], &[("b", 1.0)])],
            vec![],
            vec![],
        );
        let report = closure(&graph);
        assert!(!report.producible_resources.contains("a"));
        assert!(!report.producible_resources.contains("b"));
        assert_eq!(report.blocked.len(), 2);
    }

    #[test]
    fn equipment_capability_gate_is_enforced() {
        let lathe = EquipmentType {
            id: "lathe".into(),
            capabilities: BTreeSet::from(["turn".to_string()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.01,
        };
        let mut make = recipe("make-shaft", &[("bar", 1.0)], &[("shaft", 1.0)]);
        make.requires_capabilities = BTreeSet::from(["turn".to_string()]);
        let without = graph(&["bar", "shaft"], &[("bar", 1.0)], vec![make.clone()], vec![], vec![lathe.clone()]);
        assert!(!closure(&without).producible_resources.contains("shaft"));
        let with = graph(
            &["bar", "shaft"],
            &[("bar", 1.0)],
            vec![make],
            vec![EquipmentInstance { id: "l1".into(), kind: "lathe".into(), health: 1.0, verified: true }],
            vec![lathe],
        );
        assert!(closure(&with).producible_resources.contains("shaft"));
    }

    #[test]
    fn co_products_and_waste_are_typed_outputs() {
        let mut make = recipe("make-pair", &[("ore", 2.0)], &[("metal", 1.0)]);
        make.waste = vec![Quantity { resource: "slag".into(), amount: 0.5 }];
        let graph = graph(&["ore", "metal", "slag"], &[("ore", 2.0)], vec![make], vec![], vec![]);
        let report = executable_closure(&graph, 8);
        assert_eq!(report.produced.get("metal").copied().unwrap_or(0.0), 1.0);
        assert_eq!(report.produced.get("slag").copied().unwrap_or(0.0), 0.5);
    }

    #[test]
    fn manufactured_equipment_requires_verification_flag() {
        let press = EquipmentType {
            id: "press".into(),
            capabilities: BTreeSet::from(["stamp".to_string()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.0,
        };
        let mut make = recipe("make-press", &[("steel", 2.0)], &[]);
        make.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: false }];
        let graph = graph(&["steel"], &[("steel", 2.0)], vec![make], vec![], vec![press]);
        let report = closure(&graph);
        assert!(report.producible_equipment.contains("press"));
        // Producing the type does not grant capability until verified commissioning.
        assert!(!report.capabilities.contains("stamp"));
    }

    #[test]
    fn negative_quantities_are_rejected() {
        let graph =
            graph(&["ore"], &[("ore", 1.0)], vec![recipe("bad", &[("ore", -1.0)], &[("metal", 1.0)])], vec![], vec![]);
        assert!(matches!(graph.validate(), Err(crate::model::ValidationError::NegativeQuantity(_))));
    }

    #[test]
    fn external_dependency_candidate_is_reported() {
        let graph = graph(
            &["a", "b"],
            &[("a", 1.0)],
            vec![recipe("needs-b", &[("a", 1.0), ("b", 1.0)], &[("c", 1.0)])],
            vec![],
            vec![],
        );
        let dependencies = external_dependencies(&graph);
        assert!(dependencies.contains("b"));
        assert!(!dependencies.contains("a"));
    }
}
