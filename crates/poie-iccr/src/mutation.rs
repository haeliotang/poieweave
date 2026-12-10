// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 6 slice: deterministic mutation campaign and counterexample reduction.
//! A mutation is "detected" only when a semantic result changes; mutating
//! irrelevant fields is not counted as a kill.

use crate::closure::closure;
use crate::executable::{executable_bootstraps, Target};
use crate::model::Hypergraph;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MutationResult {
    pub name: String,
    pub detected: bool,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MutationCampaign {
    pub results: Vec<MutationResult>,
    pub killed: usize,
    pub total: usize,
    pub score: f64,
}

fn fingerprint(graph: &Hypergraph, target: &Target) -> (BTreeSet<String>, BTreeSet<String>, BTreeSet<Vec<String>>) {
    let structural = closure(graph);
    let executable = executable_bootstraps(graph, target, &[], 16, 12, 100_000)
        .map(|search| search.solutions.into_iter().map(|witness| witness.candidate_ids).collect())
        .unwrap_or_default();
    (structural.capabilities, structural.producible_resources, executable)
}

pub fn campaign(graph: &Hypergraph, target: &Target) -> MutationCampaign {
    let baseline = fingerprint(graph, target);
    let mut results = Vec::new();
    let mut check = |name: &str, mutated: &Hypergraph| {
        let current = fingerprint(mutated, target);
        let detected = current != baseline;
        let reason = if current.0 != baseline.0 {
            "capability set changed".to_string()
        } else if current.1 != baseline.1 {
            "producible resource set changed".to_string()
        } else if current.2 != baseline.2 {
            "executable outcome changed".to_string()
        } else {
            "no semantic change".to_string()
        };
        results.push(MutationResult { name: name.to_string(), detected, reason });
    };

    let mut verified_flip = graph.clone();
    for instance in &mut verified_flip.equipment {
        instance.verified = !instance.verified;
    }
    check("flip-verified-flags", &verified_flip);

    let mut inventory_starve = graph.clone();
    for amount in inventory_starve.initial_inventory.values_mut() {
        *amount = 0.0;
    }
    check("starve-inventory", &inventory_starve);

    let mut recipe_removed = graph.clone();
    if !recipe_removed.recipes.is_empty() {
        recipe_removed.recipes.remove(0);
    }
    check("remove-first-recipe", &recipe_removed);

    let mut output_removed = graph.clone();
    if let Some(recipe) = output_removed.recipes.last_mut() {
        recipe.outputs.clear();
    }
    check("remove-last-recipe-output", &output_removed);

    let mut capability_removed = graph.clone();
    for kind in capability_removed.equipment_types.values_mut() {
        kind.capabilities.clear();
    }
    check("remove-capabilities", &capability_removed);

    let killed = results.iter().filter(|result| result.detected).count();
    let total = results.len();
    MutationCampaign { results, killed, total, score: if total == 0 { 0.0 } else { killed as f64 / total as f64 } }
}

/// Greedy delta-debugging for the structural/executable mismatch (Gate 0 P3):
/// the target is structurally reachable but no bounded executable witness
/// exists. Recipes are removed while that mismatch persists, producing a
/// smaller counterexample core. Bounded infeasibility is not a proof for all
/// depths.
pub fn minimize_infeasible(
    graph: &Hypergraph,
    target: &Target,
    max_depth: u32,
    max_states: u64,
) -> Result<Hypergraph, String> {
    let mut current = graph.clone();
    let mismatched = |candidate: &Hypergraph| {
        let structural = closure(candidate);
        let resource_reachable =
            target.resources.keys().all(|resource| structural.producible_resources.contains(resource));
        let capability_reachable = target.capabilities.is_subset(&structural.capabilities);
        let executable_infeasible = executable_bootstraps(candidate, target, &[], 16, max_depth, max_states)
            .map(|search| search.solutions.is_empty())
            .unwrap_or(false);
        resource_reachable && capability_reachable && executable_infeasible
    };
    if !mismatched(&current) {
        return Err("input is not a structural/executable mismatch or search limit reached".into());
    }
    let mut changed = true;
    while changed {
        changed = false;
        for index in (0..current.recipes.len()).rev() {
            let mut candidate = current.clone();
            candidate.recipes.remove(index);
            if mismatched(&candidate) {
                current = candidate;
                changed = true;
                break;
            }
        }
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EquipmentInstance, EquipmentType, Quantity, Recipe};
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

    fn production_graph() -> Hypergraph {
        let mut make = recipe("make-part", &[("ore", 1.0)], &[("part", 1.0)]);
        make.requires_capabilities = BTreeSet::from(["stamp".into()]);
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![EquipmentInstance { id: "p1".into(), kind: "press".into(), health: 1.0, verified: true }],
            recipes: vec![make],
            initial_inventory: BTreeMap::from([("ore".into(), 2.0)]),
        }
    }

    fn target(resources: &[(&str, u64)]) -> Target {
        Target {
            capabilities: BTreeSet::new(),
            resources: resources.iter().map(|(r, a)| (r.to_string(), *a)).collect(),
        }
    }

    #[test]
    fn semantic_mutations_are_all_detected() {
        let campaign = campaign(&production_graph(), &target(&[("part", 1)]));
        assert_eq!(campaign.total, 5);
        assert_eq!(campaign.killed, 5, "results: {:?}", campaign.results);
        assert_eq!(campaign.score, 1.0);
    }

    #[test]
    fn minimizer_preserves_mismatch_and_drops_unrelated_recipe() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "x".into(), "y".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![
                recipe("too-hungry", &[("ore", 3.0)], &[("steel", 1.0)]),
                recipe("unrelated", &[("x", 1.0)], &[("y", 1.0)]),
            ],
            initial_inventory: BTreeMap::from([("ore".into(), 1.0), ("x".into(), 1.0)]),
        };
        let reduced = minimize_infeasible(&graph, &target(&[("steel", 1)]), 8, 10_000).expect("mismatch");
        assert_eq!(reduced.recipes.len(), 1);
        assert!(reduced.recipes.iter().any(|recipe| recipe.id == "too-hungry"));
    }

    #[test]
    fn minimizer_rejects_non_mismatch_inputs() {
        let graph = production_graph();
        assert!(minimize_infeasible(&graph, &target(&[("part", 1)]), 8, 10_000).is_err());
    }
}
