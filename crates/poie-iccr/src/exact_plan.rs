// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 slice: exhaustive small-scale production planning with explicit
//! feasible/optimal/infeasible/SearchLimit outcomes.
//!
//! The search enumerates bounded recipe run counts and checks resource
//! balances. It is exact only inside the declared run and state budgets.

use crate::model::Hypergraph;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

    fn search(&mut self, index: usize, runs: &mut Vec<u32>, inventory: &mut BTreeMap<String, f64>) {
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
            if count > 0 {
                let mut allowed = true;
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
            }
            runs[index] = count;
            self.search(index + 1, runs, inventory);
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
    search.search(0, &mut runs, &mut inventory);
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
}
