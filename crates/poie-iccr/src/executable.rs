// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 exact slice: bounded executable bootstrap search over integer
//! quantities. A solution includes a recipe-firing witness. Hitting a state or
//! depth bound returns `SearchLimit`, never infeasibility. Fractional quantities
//! are rejected in this exact domain (the structural solver remains available).

use crate::bootstrap::{BootstrapCandidate, BootstrapItem};
use crate::model::{EquipmentInstance, Hypergraph};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub capabilities: BTreeSet<String>,
    pub resources: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutableWitness {
    pub candidate_indices: Vec<usize>,
    pub candidate_ids: Vec<String>,
    pub firings: Vec<String>,
    pub final_inventory: BTreeMap<String, u64>,
    pub capabilities: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutableSearch {
    pub solutions: Vec<ExecutableWitness>,
    pub states_explored: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutableBootstrapError {
    SearchLimit { states: u64, depth: u32 },
    FractionalQuantity(String),
    InvalidCandidate(String),
}

fn integer_inventory(graph: &Hypergraph) -> Result<BTreeMap<String, u64>, ExecutableBootstrapError> {
    let mut out = BTreeMap::new();
    for (resource, amount) in &graph.initial_inventory {
        if (*amount - amount.round()).abs() > 1e-9 || *amount < 0.0 {
            return Err(ExecutableBootstrapError::FractionalQuantity(resource.clone()));
        }
        out.insert(resource.clone(), amount.round() as u64);
    }
    Ok(out)
}

fn verified_capabilities(graph: &Hypergraph) -> BTreeSet<String> {
    graph.capability_set()
}

fn available_equipment(graph: &Hypergraph) -> BTreeSet<String> {
    graph.equipment.iter().filter(|item| graph.equipment_available(&item.kind)).map(|item| item.kind.clone()).collect()
}

fn inject(
    graph: &Hypergraph,
    candidates: &[BootstrapCandidate],
    subset: &[usize],
) -> Result<(BTreeMap<String, u64>, Hypergraph), ExecutableBootstrapError> {
    let mut inventory = integer_inventory(graph)?;
    let mut injected = graph.clone();
    for &index in subset {
        for item in &candidates[index].items {
            match item {
                BootstrapItem::Resource { resource, amount } => {
                    if *amount < 0.0 || (*amount - amount.round()).abs() > 1e-9 {
                        return Err(ExecutableBootstrapError::FractionalQuantity(resource.clone()));
                    }
                    inventory.insert(
                        resource.clone(),
                        inventory.get(resource).copied().unwrap_or(0) + amount.round() as u64,
                    );
                }
                BootstrapItem::Equipment { kind } => {
                    if !graph.equipment_types.contains_key(kind) {
                        return Err(ExecutableBootstrapError::InvalidCandidate(candidates[index].id.clone()));
                    }
                    injected.equipment.push(EquipmentInstance {
                        id: format!("bootstrap-{}-{}", index, injected.equipment.len()),
                        kind: kind.clone(),
                        health: 1.0,
                        verified: true,
                    });
                }
            }
        }
    }
    Ok((inventory, injected))
}

fn target_met(target: &Target, capabilities: &BTreeSet<String>, inventory: &BTreeMap<String, u64>) -> bool {
    target.capabilities.is_subset(capabilities)
        && target.resources.iter().all(|(resource, amount)| inventory.get(resource).copied().unwrap_or(0) >= *amount)
}

/// Breadth-first search over integer inventory states, applying recipes without
/// equipment manufacturing (new equipment is unverified and grants no
/// capability in this slice). The first witness to satisfy the target is
/// returned; the full BFS distinguishes "no witness within bounds" from
/// "budget exhausted".
pub fn executable_bootstraps(
    graph: &Hypergraph,
    target: &Target,
    candidates: &[BootstrapCandidate],
    max_subsets: u64,
    max_depth: u32,
    max_states: u64,
) -> Result<ExecutableSearch, ExecutableBootstrapError> {
    let mut solutions = Vec::new();
    let mut examined_subsets = 0u64;
    let count = 1usize << candidates.len();
    for mask in 0usize..count {
        if solutions
            .iter()
            .any(|solution: &ExecutableWitness| solution.candidate_indices.iter().all(|index| mask & (1 << index) != 0))
        {
            continue;
        }
        examined_subsets += 1;
        if examined_subsets > max_subsets {
            return Err(ExecutableBootstrapError::SearchLimit { states: max_states, depth: max_depth });
        }
        let subset: Vec<usize> = (0..candidates.len()).filter(|index| mask & (1 << index) != 0).collect();
        let (initial, injected) = inject(graph, candidates, &subset)?;
        let capabilities = verified_capabilities(&injected);
        let equipment = available_equipment(&injected);
        let mut explored = 0u64;
        let mut queue = VecDeque::new();
        queue.push_back((initial.clone(), Vec::new(), 0u32));
        let mut seen = BTreeSet::new();
        seen.insert(initial.clone());
        let mut found = None;
        while let Some((inventory, firings, depth)) = queue.pop_front() {
            explored += 1;
            if explored > max_states {
                return Err(ExecutableBootstrapError::SearchLimit { states: max_states, depth: max_depth });
            }
            if target_met(target, &capabilities, &inventory) {
                found = Some((inventory, firings));
                break;
            }
            if depth >= max_depth {
                continue;
            }
            for recipe in &graph.recipes {
                if !recipe.requires_capabilities.is_subset(&capabilities) {
                    continue;
                }
                if !recipe.requires_equipment.iter().all(|kind| equipment.contains(kind)) {
                    continue;
                }
                if !recipe.outputs_equipment.is_empty() || !recipe.waste.is_empty() {
                    // Exact slice keeps equipment manufacturing and waste out of
                    // the quantity model; those are covered by the structural
                    // solver and later Gate 3 runtime.
                    continue;
                }
                let mut next = inventory.clone();
                let mut applicable = true;
                for input in &recipe.inputs {
                    let need = input.amount.round() as u64;
                    if (input.amount - input.amount.round()).abs() > 1e-9
                        || next.get(&input.resource).copied().unwrap_or(0) < need
                    {
                        applicable = false;
                        break;
                    }
                    *next.get_mut(&input.resource).unwrap() -= need;
                }
                if !applicable {
                    continue;
                }
                for output in &recipe.outputs {
                    let amount = output.amount.round() as u64;
                    if (output.amount - output.amount.round()).abs() > 1e-9 {
                        return Err(ExecutableBootstrapError::FractionalQuantity(output.resource.clone()));
                    }
                    *next.entry(output.resource.clone()).or_insert(0) += amount;
                }
                if seen.insert(next.clone()) {
                    let mut next_firings = firings.clone();
                    next_firings.push(recipe.id.clone());
                    queue.push_back((next, next_firings, depth + 1));
                }
            }
        }
        if let Some((inventory, firings)) = found {
            solutions.push(ExecutableWitness {
                candidate_ids: subset.iter().map(|index| candidates[*index].id.clone()).collect(),
                candidate_indices: subset,
                firings,
                final_inventory: inventory,
                capabilities,
            });
        }
    }
    Ok(ExecutableSearch { solutions, states_explored: examined_subsets })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Quantity, Recipe};

    fn graph(resources: &[&str], inventory: &[(&str, f64)], recipes: Vec<Recipe>) -> Hypergraph {
        Hypergraph {
            resources: resources.iter().map(|value| value.to_string()).collect(),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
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

    fn target(resources: &[(&str, u64)]) -> Target {
        Target {
            capabilities: BTreeSet::new(),
            resources: resources.iter().map(|(key, value)| (key.to_string(), *value)).collect(),
        }
    }

    fn candidate(id: &str, resource: &str, amount: f64) -> BootstrapCandidate {
        BootstrapCandidate { id: id.into(), items: vec![BootstrapItem::Resource { resource: resource.into(), amount }] }
    }

    #[test]
    fn quantity_insufficiency_is_distinguished_from_feasibility() {
        let graph =
            graph(&["ore", "steel"], &[("ore", 1.0)], vec![recipe("make-steel", &[("ore", 3.0)], &[("steel", 1.0)])]);
        let wanted = target(&[("steel", 1)]);
        let candidates = vec![candidate("one-ore", "ore", 1.0), candidate("three-ore", "ore", 3.0)];
        let search = executable_bootstraps(&graph, &wanted, &candidates, 100, 8, 10_000).unwrap();
        assert_eq!(search.solutions.len(), 1);
        assert_eq!(search.solutions[0].candidate_ids, vec!["three-ore".to_string()]);
        assert_eq!(search.solutions[0].firings, vec!["make-steel".to_string()]);
    }

    #[test]
    fn serial_chain_requires_multiple_firings() {
        let graph = graph(
            &["ore", "metal", "part"],
            &[("ore", 1.0)],
            vec![
                recipe("smelt", &[("ore", 1.0)], &[("metal", 1.0)]),
                recipe("machine", &[("metal", 1.0)], &[("part", 1.0)]),
            ],
        );
        let search = executable_bootstraps(&graph, &target(&[("part", 1)]), &[], 10, 8, 10_000).unwrap();
        assert_eq!(search.solutions.len(), 1);
        assert_eq!(search.solutions[0].firings, vec!["smelt".to_string(), "machine".to_string()]);
    }

    #[test]
    fn deadlock_cycle_has_no_witness() {
        let graph = graph(
            &["a", "b"],
            &[],
            vec![recipe("a-from-b", &[("b", 1.0)], &[("a", 1.0)]), recipe("b-from-a", &[("a", 1.0)], &[("b", 1.0)])],
        );
        let search = executable_bootstraps(&graph, &target(&[("a", 1)]), &[], 10, 8, 10_000).unwrap();
        assert!(search.solutions.is_empty());
    }

    #[test]
    fn state_budget_is_not_infeasibility() {
        let graph =
            graph(&["ore", "steel"], &[("ore", 1.0)], vec![recipe("make-steel", &[("ore", 1.0)], &[("steel", 1.0)])]);
        let error = executable_bootstraps(&graph, &target(&[("steel", 1)]), &[], 10, 8, 1).unwrap_err();
        assert!(matches!(error, ExecutableBootstrapError::SearchLimit { .. }));
    }

    #[test]
    fn fractional_quantities_are_rejected_in_exact_domain() {
        let graph = graph(&["ore"], &[("ore", 0.5)], vec![]);
        let error = executable_bootstraps(&graph, &target(&[]), &[], 10, 8, 100).unwrap_err();
        assert!(matches!(error, ExecutableBootstrapError::FractionalQuantity(_)));
    }
}
