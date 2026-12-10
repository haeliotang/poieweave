// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 6 slice: property and mutation checks over the closure/executable
//! semantics. These are deterministic seeded tests, not a full proof.
#![cfg(test)]

use crate::closure::closure;
use crate::executable::executable_bootstraps;
use crate::model::{EquipmentType, Hypergraph, Quantity, Recipe};
use crate::ExecutableSearch;
use std::collections::{BTreeMap, BTreeSet};

fn recipe(id: &str, inputs: &[(&str, f64)], outputs: &[(&str, f64)]) -> Recipe {
    Recipe {
        id: id.into(),
        inputs: inputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
        outputs: outputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
        outputs_equipment: vec![],
        requires_capabilities: BTreeSet::new(),
        requires_equipment: vec![],
        duration_s: 1.0,
        energy_j: 0.0,
        waste: vec![],
        verified: true,
    }
}

fn base_chain(length: usize) -> Hypergraph {
    let mut resources = BTreeSet::from(["r0".to_string()]);
    let mut recipes = Vec::new();
    for index in 0..length {
        resources.insert(format!("r{}", index + 1));
        recipes.push(recipe(
            &format!("step{index}"),
            &[(&format!("r{index}"), 1.0)],
            &[(&format!("r{}", index + 1), 1.0)],
        ));
    }
    Hypergraph {
        resources,
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes,
        initial_inventory: BTreeMap::from([("r0".to_string(), 1.0)]),
    }
}

fn lcg(state: &mut u64) -> u64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *state
}

mod tests {
    use super::*;

    #[test]
    fn closure_is_monotone_under_inventory_increase() {
        let mut graph = base_chain(6);
        let before = closure(&graph);
        graph.initial_inventory.insert("r3".into(), 1.0);
        let after = closure(&graph);
        assert!(before.producible_resources.is_subset(&after.producible_resources));
        assert!(before.capabilities.is_subset(&after.capabilities));
    }

    #[test]
    fn closure_is_idempotent_on_producible_inventory() {
        let graph = base_chain(6);
        let first = closure(&graph);
        let mut saturated = graph.clone();
        for resource in &first.producible_resources {
            saturated.initial_inventory.entry(resource.clone()).or_insert(1.0);
        }
        let second = closure(&saturated);
        assert_eq!(first.producible_resources, second.producible_resources);
        assert_eq!(first.producible_equipment, second.producible_equipment);
    }

    #[test]
    fn randomized_closure_stays_monotone() {
        let mut seed = 42u64;
        for _ in 0..20 {
            let length = 2 + (lcg(&mut seed) % 8) as usize;
            let mut graph = base_chain(length);
            let before = closure(&graph);
            let resource = format!("r{}", lcg(&mut seed) % (length as u64 + 1));
            graph.initial_inventory.insert(resource.clone(), 1.0);
            let after = closure(&graph);
            assert!(before.producible_resources.is_subset(&after.producible_resources), "resource {resource}");
        }
    }

    #[test]
    fn executable_witness_replays_legally() {
        let graph = base_chain(4);
        let target = crate::executable::Target {
            capabilities: BTreeSet::new(),
            resources: BTreeMap::from([("r4".to_string(), 1u64)]),
        };
        let search: ExecutableSearch = executable_bootstraps(&graph, &target, &[], 16, 12, 100_000).expect("search");
        assert_eq!(search.solutions.len(), 1);
        let witness = &search.solutions[0];
        let mut inventory = graph.initial_inventory.clone();
        for firing in &witness.firings {
            let recipe = graph.recipes.iter().find(|recipe| &recipe.id == firing).expect("known recipe");
            for input in &recipe.inputs {
                *inventory.get_mut(&input.resource).unwrap() -= input.amount;
                assert!(inventory[&input.resource] >= 0.0);
            }
            for output in &recipe.outputs {
                *inventory.entry(output.resource.clone()).or_insert(0.0) += output.amount;
            }
        }
        assert!(inventory.get("r4").copied().unwrap_or(0.0) >= 1.0);
    }

    #[test]
    fn verified_flag_mutation_removes_capability() {
        let mut graph = base_chain(2);
        graph.equipment_types.insert(
            "machine".into(),
            EquipmentType {
                id: "machine".into(),
                capabilities: BTreeSet::from(["make".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        );
        graph.equipment.push(crate::model::EquipmentInstance {
            id: "m1".into(),
            kind: "machine".into(),
            health: 1.0,
            verified: true,
        });
        assert!(closure(&graph).capabilities.contains("make"));
        graph.equipment[0].verified = false;
        assert!(!closure(&graph).capabilities.contains("make"));
    }
}
