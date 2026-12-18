// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 slice: exhaustive small-scale production planning with explicit
//! feasible/optimal/infeasible/SearchLimit outcomes.
//!
//! The search enumerates bounded recipe run counts and checks resource
//! balances. It is exact only inside the declared run and state budgets.

use crate::model::Hypergraph;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactStep {
    pub recipe: String,
    pub runs: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExactOutcome {
    /// Search completed; this is a minimum-cost plan.
    Optimal { steps: Vec<ExactStep>, cost: u32 },
    /// A feasible plan exists but optimality was not proven within budget.
    Feasible { steps: Vec<ExactStep>, cost: u32 },
    /// Search completed with no plan.
    Infeasible,
    /// Budget exhausted before completion.
    SearchLimit { explored: u64 },
}

const MICRO: f64 = 1_000_000.0;

fn micro(amount: f64) -> i64 {
    (amount * MICRO).round() as i64
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ExactState {
    inventory: Vec<i64>,
    equipment: BTreeMap<String, u32>,
    capabilities: BTreeSet<String>,
    runs: Vec<u32>,
}

struct ExactSearch<'a> {
    graph: &'a Hypergraph,
    target: &'a BTreeMap<String, u64>,
    resources: Vec<String>,
    max_runs: u32,
    state_budget: u64,
}

impl<'a> ExactSearch<'a> {
    fn settle(&self, state: &ExactState) -> bool {
        self.target.iter().all(|(resource, need)| {
            let index = self.resources.iter().position(|item| item == resource);
            index.is_some_and(|index| state.inventory[index] >= micro(*need as f64))
        })
    }

    fn initial_state(&self) -> ExactState {
        let mut inventory = vec![0i64; self.resources.len()];
        for (resource, amount) in &self.graph.initial_inventory {
            if let Some(index) = self.resources.iter().position(|item| item == resource) {
                inventory[index] = micro(*amount);
            }
        }
        let mut equipment: BTreeMap<String, u32> = BTreeMap::new();
        let mut capabilities = BTreeSet::new();
        for instance in &self.graph.equipment {
            if !instance.verified {
                continue;
            }
            let Some(kind) = self.graph.equipment_types.get(&instance.kind) else { continue };
            // A degraded/failed asset below min_health is not a usable provider,
            // even though it is marked verified.
            if instance.health + 1e-9 < kind.min_health {
                continue;
            }
            *equipment.entry(instance.kind.clone()).or_insert(0) += 1;
            capabilities.extend(kind.capabilities.iter().cloned());
        }
        ExactState { inventory, equipment, capabilities, runs: vec![0; self.graph.recipes.len()] }
    }

    fn search(&self) -> ExactOutcome {
        let mut queue: VecDeque<ExactState> = VecDeque::new();
        let mut visited: BTreeSet<ExactState> = BTreeSet::new();
        let initial = self.initial_state();
        visited.insert(initial.clone());
        queue.push_back(initial);
        let mut explored = 0u64;
        while let Some(state) = queue.pop_front() {
            if explored >= self.state_budget {
                return ExactOutcome::SearchLimit { explored };
            }
            explored += 1;
            if self.settle(&state) {
                let cost: u32 = state.runs.iter().sum();
                let steps = self
                    .graph
                    .recipes
                    .iter()
                    .zip(state.runs.iter())
                    .filter(|(_, count)| **count > 0)
                    .map(|(recipe, count)| ExactStep { recipe: recipe.id.clone(), runs: *count })
                    .collect();
                return ExactOutcome::Optimal { steps, cost };
            }
            for (index, recipe) in self.graph.recipes.iter().enumerate() {
                if state.runs[index] >= self.max_runs {
                    continue;
                }
                if !recipe.requires_capabilities.is_subset(&state.capabilities) {
                    continue;
                }
                if recipe.requires_equipment.iter().any(|kind| state.equipment.get(kind).copied().unwrap_or(0) == 0) {
                    continue;
                }
                let mut next_inventory = state.inventory.clone();
                let mut applicable = true;
                for input in &recipe.inputs {
                    let Some(position) = self.resources.iter().position(|item| item == &input.resource) else {
                        applicable = false;
                        break;
                    };
                    let need = micro(input.amount);
                    if next_inventory[position] < need {
                        applicable = false;
                        break;
                    }
                    next_inventory[position] -= need;
                }
                if !applicable {
                    continue;
                }
                for output in &recipe.outputs {
                    if let Some(position) = self.resources.iter().position(|item| item == &output.resource) {
                        next_inventory[position] += micro(output.amount);
                    }
                }
                let mut next_equipment = state.equipment.clone();
                let mut next_capabilities = state.capabilities.clone();
                for equipment_output in &recipe.outputs_equipment {
                    if equipment_output.verified_on_completion && equipment_output.count > 0 {
                        *next_equipment.entry(equipment_output.kind.clone()).or_insert(0) += equipment_output.count;
                        if let Some(kind) = self.graph.equipment_types.get(&equipment_output.kind) {
                            next_capabilities.extend(kind.capabilities.iter().cloned());
                        }
                    }
                }
                let mut next_runs = state.runs.clone();
                next_runs[index] += 1;
                let next = ExactState {
                    inventory: next_inventory,
                    equipment: next_equipment,
                    capabilities: next_capabilities,
                    runs: next_runs,
                };
                if visited.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
        }
        ExactOutcome::Infeasible
    }
}

pub fn exact_plan(
    graph: &Hypergraph,
    target: &BTreeMap<String, u64>,
    max_runs: u32,
    state_budget: u64,
) -> ExactOutcome {
    let mut resources: BTreeSet<String> = graph.resources.clone();
    resources.extend(graph.initial_inventory.keys().cloned());
    resources.extend(target.keys().cloned());
    for recipe in &graph.recipes {
        resources.extend(recipe.inputs.iter().map(|flow| flow.resource.clone()));
        resources.extend(recipe.outputs.iter().map(|flow| flow.resource.clone()));
    }
    let search = ExactSearch { graph, target, resources: resources.into_iter().collect(), max_runs, state_budget };
    search.search()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Quantity, Recipe};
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

    fn graph() -> Hypergraph {
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![
                recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]),
                recipe("machine", &[("steel", 1.0)], &[("part", 1.0)]),
            ],
            initial_inventory: BTreeMap::from([("ore".into(), 2.0)]),
        }
    }

    #[test]
    fn exact_chain_is_optimal() {
        let outcome = exact_plan(&graph(), &BTreeMap::from([("part".to_string(), 1)]), 2, 10_000);
        assert!(matches!(outcome, ExactOutcome::Optimal { cost: 2, .. }), "{outcome:?}");
    }

    #[test]
    fn unproducible_target_is_infeasible() {
        let outcome = exact_plan(&graph(), &BTreeMap::from([("unobtainium".to_string(), 1)]), 2, 10_000);
        assert_eq!(outcome, ExactOutcome::Infeasible);
    }

    #[test]
    fn tiny_budget_reports_search_limit_not_infeasible() {
        let outcome = exact_plan(&graph(), &BTreeMap::from([("part".to_string(), 1)]), 2, 1);
        assert!(matches!(outcome, ExactOutcome::SearchLimit { .. }), "{outcome:?}");
    }

    #[test]
    fn gated_recipe_requires_created_or_initial_equipment() {
        let mut manual = recipe("make-press-manual", &[("steel", 2.0)], &[]);
        manual.outputs_equipment =
            vec![crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        let mut unverified = manual.clone();
        unverified.id = "make-press-unverified".into();
        unverified.outputs_equipment[0].verified_on_completion = false;
        let mut stamp = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let press = crate::model::EquipmentType {
            id: "press".into(),
            capabilities: BTreeSet::from(["stamp".into()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.0,
        };
        let mut graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([("press".to_string(), press)]),
            equipment: vec![],
            recipes: vec![recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]), manual, stamp.clone()],
            initial_inventory: BTreeMap::from([("ore".into(), 3.0)]),
        };
        let target = BTreeMap::from([("part".to_string(), 1)]);
        // Without initial equipment, the manual press creation must be included.
        match exact_plan(&graph, &target, 8, 100_000) {
            ExactOutcome::Optimal { cost, .. } => assert_eq!(cost, 5),
            other => panic!("expected gated optimum 5, got {other:?}"),
        }
        // With a verified initial press, stamping is directly reachable.
        graph.equipment = vec![crate::model::EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }];
        match exact_plan(&graph, &target, 8, 100_000) {
            ExactOutcome::Optimal { cost, .. } => assert_eq!(cost, 2),
            other => panic!("expected gated optimum 2, got {other:?}"),
        }
        // Unverified creation alone never grants the capability.
        graph.equipment.clear();
        graph.recipes = vec![
            recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]),
            {
                let mut item = unverified;
                item.id = "make-press-unverified".into();
                item
            },
            stamp,
        ];
        assert!(matches!(exact_plan(&graph, &target, 8, 100_000), ExactOutcome::Infeasible));
    }
    #[test]
    fn requires_equipment_is_enforced() {
        let mut smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
        smelt.requires_equipment = vec!["press".into()];
        let press = crate::model::EquipmentType {
            id: "press".into(),
            capabilities: BTreeSet::new(),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.0,
        };
        let mut graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into()]),
            equipment_types: BTreeMap::from([("press".to_string(), press)]),
            equipment: vec![],
            recipes: vec![smelt],
            initial_inventory: BTreeMap::from([("ore".into(), 1.0)]),
        };
        let target = BTreeMap::from([("steel".to_string(), 1)]);
        assert_eq!(exact_plan(&graph, &target, 4, 10_000), ExactOutcome::Infeasible);
        graph.equipment = vec![crate::model::EquipmentInstance {
            id: "p1".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }];
        assert!(matches!(exact_plan(&graph, &target, 4, 10_000), ExactOutcome::Optimal { cost: 1, .. }));
    }

    #[test]
    fn degraded_initial_equipment_does_not_grant_capability() {
        let mut stamp = recipe("stamp", &[], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                crate::model::EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.5,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![crate::model::EquipmentInstance {
                id: "p1".into(),
                kind: "press".into(),
                health: 0.1,
                verified: true,
            }],
            recipes: vec![stamp],
            initial_inventory: BTreeMap::new(),
        };
        assert_eq!(exact_plan(&graph, &BTreeMap::from([("part".to_string(), 1)]), 4, 10_000), ExactOutcome::Infeasible);
    }

    #[test]
    fn capability_creation_is_independent_of_recipe_declaration_order() {
        let mut make_press = recipe("make-press", &[], &[]);
        make_press.outputs_equipment =
            vec![crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        let mut stamp = recipe("stamp", &[], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                crate::model::EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![],
            recipes: vec![stamp, make_press],
            initial_inventory: BTreeMap::new(),
        };
        assert!(matches!(
            exact_plan(&graph, &BTreeMap::from([("part".to_string(), 1)]), 4, 10_000),
            ExactOutcome::Optimal { cost: 2, .. }
        ));
    }
    #[test]
    fn settle_requires_exact_target_not_one_micro_unit_short() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["x".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![],
            initial_inventory: BTreeMap::from([("x".into(), 0.999999)]),
        };
        assert_eq!(exact_plan(&graph, &BTreeMap::from([("x".to_string(), 1)]), 1, 100), ExactOutcome::Infeasible);
    }
}
