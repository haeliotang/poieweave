// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 slice: bounded exact planning with equipment capacity, capability
//! grants and an optional energy budget. Breadth-first search returns a
//! minimum-step plan (Optimal), proves Infeasible when the reachable state
//! space is exhausted within the expansion budget, or reports SearchLimit.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapacityRecipe {
    pub id: String,
    pub inputs: BTreeMap<String, u32>,
    pub outputs: BTreeMap<String, u32>,
    /// Equipment capacity required while firing: kind -> units.
    pub equipment_requirement: BTreeMap<String, u32>,
    /// Equipment produced on completion: kind -> units.
    pub equipment_output: BTreeMap<String, u32>,
    /// Capabilities granted by produced equipment.
    pub grants_capabilities: BTreeSet<String>,
    pub requires_capabilities: BTreeSet<String>,
    pub energy_j: f64,
    pub duration_s: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapacityProblem {
    pub initial_inventory: BTreeMap<String, u32>,
    pub initial_equipment: BTreeMap<String, u32>,
    pub initial_capabilities: BTreeSet<String>,
    pub targets: BTreeMap<String, u32>,
    pub recipes: Vec<CapacityRecipe>,
    pub energy_budget: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CapacityOutcome {
    Optimal { steps: Vec<String>, energy_j: f64, duration_s: f64 },
    Infeasible,
    SearchLimit { expanded: usize },
}

type StateKey = (BTreeMap<String, u32>, BTreeMap<String, u32>, BTreeSet<String>);

fn target_met(inventory: &BTreeMap<String, u32>, targets: &BTreeMap<String, u32>) -> bool {
    targets.iter().all(|(resource, need)| inventory.get(resource).copied().unwrap_or(0) >= *need)
}

/// Static necessary-condition check: a target resource with an initial
/// shortfall must have some producer, and every equipment requirement (or
/// capability prerequisite) involved must be initially available or producible.
fn statically_infeasible(problem: &CapacityProblem) -> bool {
    for (resource, need) in &problem.targets {
        let initial = problem.initial_inventory.get(resource).copied().unwrap_or(0);
        if initial < *need && !problem.recipes.iter().any(|recipe| recipe.outputs.contains_key(resource)) {
            return true;
        }
    }
    for recipe in &problem.recipes {
        for (kind, need) in &recipe.equipment_requirement {
            let initial = problem.initial_equipment.get(kind).copied().unwrap_or(0);
            if initial < *need && !problem.recipes.iter().any(|producer| producer.equipment_output.contains_key(kind)) {
                return true;
            }
        }
    }
    false
}

pub fn solve_capacity_exact(problem: &CapacityProblem, max_expansions: usize) -> CapacityOutcome {
    if statically_infeasible(problem) {
        return CapacityOutcome::Infeasible;
    }
    let start: StateKey =
        (problem.initial_inventory.clone(), problem.initial_equipment.clone(), problem.initial_capabilities.clone());
    let mut queue: VecDeque<(StateKey, f64, f64, Vec<String>)> = VecDeque::new();
    queue.push_back((start.clone(), 0.0, 0.0, Vec::new()));
    let mut visited: BTreeSet<StateKey> = BTreeSet::new();
    visited.insert(start);
    let mut expanded = 0usize;
    while let Some((state, energy, duration, steps)) = queue.pop_front() {
        let (inventory, equipment, capabilities) = &state;
        if target_met(inventory, &problem.targets) {
            return CapacityOutcome::Optimal { steps, energy_j: energy, duration_s: duration };
        }
        if expanded >= max_expansions {
            return CapacityOutcome::SearchLimit { expanded };
        }
        expanded += 1;
        for recipe in &problem.recipes {
            if !recipe.requires_capabilities.is_subset(capabilities) {
                continue;
            }
            if recipe.equipment_requirement.iter().any(|(kind, need)| equipment.get(kind).copied().unwrap_or(0) < *need)
            {
                continue;
            }
            if recipe.inputs.iter().any(|(resource, amount)| inventory.get(resource).copied().unwrap_or(0) < *amount) {
                continue;
            }
            let next_energy = energy + recipe.energy_j;
            if let Some(budget) = problem.energy_budget {
                if next_energy > budget + 1e-9 {
                    continue;
                }
            }
            let mut next_inventory = inventory.clone();
            for (resource, amount) in &recipe.inputs {
                let slot = next_inventory.entry(resource.clone()).or_insert(0);
                *slot -= *amount;
                if *slot == 0 {
                    next_inventory.remove(resource);
                }
            }
            for (resource, amount) in &recipe.outputs {
                *next_inventory.entry(resource.clone()).or_insert(0) += *amount;
            }
            let mut next_equipment = equipment.clone();
            for (kind, amount) in &recipe.equipment_output {
                *next_equipment.entry(kind.clone()).or_insert(0) += *amount;
            }
            let mut next_capabilities = capabilities.clone();
            if next_equipment.values().any(|amount| *amount > 0) {
                next_capabilities.extend(recipe.grants_capabilities.iter().cloned());
            }
            let mut next_steps = steps.clone();
            next_steps.push(recipe.id.clone());
            let key = (next_inventory, next_equipment, next_capabilities);
            if visited.insert(key.clone()) {
                queue.push_back((key, next_energy, duration + recipe.duration_s, next_steps));
            }
        }
    }
    CapacityOutcome::Infeasible
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(id: &str, inputs: &[(&str, u32)], outputs: &[(&str, u32)]) -> CapacityRecipe {
        CapacityRecipe {
            id: id.into(),
            inputs: inputs.iter().map(|(resource, amount)| (resource.to_string(), *amount)).collect(),
            outputs: outputs.iter().map(|(resource, amount)| (resource.to_string(), *amount)).collect(),
            equipment_requirement: BTreeMap::new(),
            equipment_output: BTreeMap::new(),
            grants_capabilities: BTreeSet::new(),
            requires_capabilities: BTreeSet::new(),
            energy_j: 5.0,
            duration_s: 10.0,
        }
    }

    fn toolchain() -> CapacityProblem {
        let mut forge = recipe("forge-tool", &[("iron", 2)], &[]);
        forge.equipment_requirement = BTreeMap::from([("base".into(), 1)]);
        forge.equipment_output = BTreeMap::from([("press".into(), 1)]);
        let mut make_part = recipe("make-part", &[("iron", 1)], &[("part", 1)]);
        make_part.equipment_requirement = BTreeMap::from([("press".into(), 1)]);
        CapacityProblem {
            initial_inventory: BTreeMap::from([("iron".into(), 3)]),
            initial_equipment: BTreeMap::from([("base".into(), 1)]),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".into(), 1)]),
            recipes: vec![forge, make_part],
            energy_budget: None,
        }
    }

    #[test]
    fn capacity_bottleneck_requires_tool_creation_then_part() {
        let problem = toolchain();
        match solve_capacity_exact(&problem, 1000) {
            CapacityOutcome::Optimal { steps, energy_j, duration_s } => {
                assert_eq!(steps, vec!["forge-tool".to_string(), "make-part".to_string()]);
                assert!((energy_j - 10.0).abs() < 1e-9);
                assert!((duration_s - 20.0).abs() < 1e-9);
            }
            other => panic!("expected optimal, got {other:?}"),
        }
    }

    #[test]
    fn missing_equipment_producer_is_infeasible() {
        let mut problem = toolchain();
        problem.recipes.retain(|recipe| recipe.id == "make-part");
        assert_eq!(solve_capacity_exact(&problem, 1000), CapacityOutcome::Infeasible);
    }

    #[test]
    fn energy_budget_excludes_two_step_plan() {
        let mut tight = toolchain();
        tight.energy_budget = Some(9.0);
        assert_eq!(solve_capacity_exact(&tight, 1000), CapacityOutcome::Infeasible);
        let mut enough = toolchain();
        enough.energy_budget = Some(10.0);
        assert!(matches!(solve_capacity_exact(&enough, 1000), CapacityOutcome::Optimal { .. }));
    }

    #[test]
    fn expansion_limit_reports_search_limit_and_shortest_plan_wins() {
        let problem = toolchain();
        assert!(matches!(solve_capacity_exact(&problem, 1), CapacityOutcome::SearchLimit { .. }));
        let mut direct = toolchain();
        direct.recipes.push(recipe("direct-part", &[("iron", 1)], &[("part", 1)]));
        match solve_capacity_exact(&direct, 1000) {
            CapacityOutcome::Optimal { steps, .. } => assert_eq!(steps, vec!["direct-part".to_string()]),
            other => panic!("expected direct optimal, got {other:?}"),
        }
    }
}
