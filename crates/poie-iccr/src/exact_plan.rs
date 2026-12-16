// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 slice: exhaustive small-scale production planning with explicit
//! feasible/optimal/infeasible/SearchLimit outcomes.
//!
//! The search enumerates bounded recipe run counts and checks resource
//! balances. It is exact only inside the declared run and state budgets.

use crate::model::Hypergraph;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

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

struct ExactSearch<'a> {
    graph: &'a Hypergraph,
    target: &'a BTreeMap<String, u64>,
    max_runs: u32,
    state_budget: u64,
    explored: u64,
    best: Option<(Vec<ExactStep>, u32)>,
    exhausted: bool,
}

impl<'a> ExactSearch<'a> {
    fn settle(&self, inventory: &BTreeMap<String, f64>) -> bool {
        self.target
            .iter()
            .all(|(resource, need)| inventory.get(resource).copied().unwrap_or(0.0) + 1e-9 >= *need as f64)
    }

    fn search(
        &mut self,
        index: usize,
        runs: &mut Vec<u32>,
        inventory: &mut BTreeMap<String, f64>,
        capabilities: &BTreeSet<String>,
    ) {
        if self.explored >= self.state_budget {
            self.exhausted = true;
            return;
        }
        self.explored += 1;
        if self.settle(inventory) {
            let cost: u32 = runs.iter().sum();
            let steps = self
                .graph
                .recipes
                .iter()
                .zip(runs.iter())
                .filter(|(_, count)| **count > 0)
                .map(|(recipe, count)| ExactStep { recipe: recipe.id.clone(), runs: *count })
                .collect();
            if self.best.as_ref().is_none_or(|(_, best)| cost < *best) {
                self.best = Some((steps, cost));
            }
            return;
        }
        if index >= self.graph.recipes.len() {
            return;
        }
        let recipe = self.graph.recipes[index].clone();
        for count in 0..=self.max_runs {
            let mut next_capabilities = capabilities.clone();
            if count > 0 {
                let mut allowed = true;
                if !recipe.requires_capabilities.is_subset(capabilities) {
                    allowed = false;
                }
                for input in &recipe.inputs {
                    let available = inventory.get(&input.resource).copied().unwrap_or(0.0);
                    if available + 1e-9 < input.amount * count as f64 {
                        allowed = false;
                        break;
                    }
                }
                if !allowed {
                    if count == 0 {
                        continue;
                    }
                    break;
                }
                for input in &recipe.inputs {
                    *inventory.entry(input.resource.clone()).or_insert(0.0) -= input.amount * count as f64;
                }
                for output in &recipe.outputs {
                    *inventory.entry(output.resource.clone()).or_insert(0.0) += output.amount * count as f64;
                }
                for equipment_output in &recipe.outputs_equipment {
                    if equipment_output.verified_on_completion {
                        if let Some(kind) = self.graph.equipment_types.get(&equipment_output.kind) {
                            next_capabilities.extend(kind.capabilities.iter().cloned());
                        }
                    }
                }
            }
            runs[index] = count;
            self.search(index + 1, runs, inventory, &next_capabilities);
            if count > 0 {
                for input in &recipe.inputs {
                    *inventory.entry(input.resource.clone()).or_insert(0.0) += input.amount * count as f64;
                }
                for output in &recipe.outputs {
                    *inventory.entry(output.resource.clone()).or_insert(0.0) -= output.amount * count as f64;
                }
            }
            runs[index] = 0;
            if self.exhausted {
                return;
            }
        }
    }
}

pub fn exact_plan(
    graph: &Hypergraph,
    target: &BTreeMap<String, u64>,
    max_runs: u32,
    state_budget: u64,
) -> ExactOutcome {
    let mut search = ExactSearch { graph, target, max_runs, state_budget, explored: 0, best: None, exhausted: false };
    let mut runs = vec![0u32; graph.recipes.len()];
    let mut inventory: BTreeMap<String, f64> = graph.initial_inventory.clone();
    let mut capabilities = BTreeSet::new();
    for instance in &graph.equipment {
        if instance.verified {
            if let Some(kind) = graph.equipment_types.get(&instance.kind) {
                capabilities.extend(kind.capabilities.iter().cloned());
            }
        }
    }
    search.search(0, &mut runs, &mut inventory, &capabilities);
    match (search.best, search.exhausted) {
        (Some((steps, cost)), false) => ExactOutcome::Optimal { steps, cost },
        (Some((steps, cost)), true) => ExactOutcome::Feasible { steps, cost },
        (None, true) => ExactOutcome::SearchLimit { explored: search.explored },
        (None, false) => ExactOutcome::Infeasible,
    }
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
}
