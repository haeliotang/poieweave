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
    /// Equipment kind -> capabilities genuinely provided by that kind. A
    /// recipe's `grants_capabilities` is only effective when a produced
    /// equipment kind provides that capability here.
    #[serde(default)]
    pub equipment_capabilities: BTreeMap<String, BTreeSet<String>>,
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
    // Do not reject the whole problem because some recipe has an
    // unproducible equipment requirement: that recipe may be irrelevant to
    // reaching the target. The BFS enforces requirements only when a recipe is
    // fired, so unreachable irrelevant recipes naturally stay unused.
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
    // For the same physical state, a path that has spent less energy dominates
    // one that has spent more: future choices and budget depend only on the
    // state and remaining budget. Keep the best energy per state (do not use a
    // plain visited set), otherwise a more expensive prefix can prune a
    // lower-energy path and cause a false Infeasible/SearchLimit result.
    let mut best_energy: BTreeMap<StateKey, f64> = BTreeMap::new();
    best_energy.insert(start, 0.0);
    let mut expanded = 0usize;
    while let Some((state, energy, duration, steps)) = queue.pop_front() {
        if let Some(best) = best_energy.get(&state) {
            if energy > *best + 1e-9 {
                continue;
            }
        }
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
            // Capabilities are granted only by a verified equipment output
            // whose kind actually provides that capability; recipe-wide
            // grants without a provider kind binding are ignored.
            for (kind, amount) in &recipe.equipment_output {
                if *amount == 0 {
                    continue;
                }
                if let Some(provided) = problem.equipment_capabilities.get(kind) {
                    for capability in provided {
                        if recipe.grants_capabilities.contains(capability) {
                            next_capabilities.insert(capability.clone());
                        }
                    }
                }
            }
            let mut next_steps = steps.clone();
            next_steps.push(recipe.id.clone());
            let key = (next_inventory, next_equipment, next_capabilities);
            let improved = match best_energy.get(&key) {
                Some(best) => next_energy + 1e-9 < *best,
                None => true,
            };
            if improved {
                best_energy.insert(key.clone(), next_energy);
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
            equipment_capabilities: BTreeMap::new(),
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
    #[test]
    fn lower_energy_path_to_same_state_is_not_pruned() {
        let mut expensive = recipe("expensive", &[("ore", 1)], &[("mid", 1)]);
        expensive.energy_j = 8.0;
        let mut cheap = recipe("cheap", &[("ore", 1)], &[("mid", 1)]);
        cheap.energy_j = 1.0;
        let mut finish = recipe("finish", &[("mid", 1)], &[("part", 1)]);
        finish.energy_j = 5.0;
        let problem = CapacityProblem {
            initial_inventory: BTreeMap::from([("ore".to_string(), 1)]),
            initial_equipment: BTreeMap::new(),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".to_string(), 1)]),
            recipes: vec![expensive, cheap, finish],
            energy_budget: Some(8.0),
            equipment_capabilities: BTreeMap::new(),
        };
        match solve_capacity_exact(&problem, 1000) {
            CapacityOutcome::Optimal { steps, energy_j, .. } => {
                assert_eq!(steps, vec!["cheap".to_string(), "finish".to_string()]);
                assert!((energy_j - 6.0).abs() < 1e-9);
            }
            other => panic!("lower-energy path must be found, got {other:?}"),
        }
    }

    #[test]
    fn capability_grant_requires_equipment_output() {
        let mut free = recipe("free-capability", &[("ore", 1)], &[("marker", 1)]);
        free.grants_capabilities = BTreeSet::from(["magic".to_string()]);
        // no equipment_output at all
        let mut uses = recipe("uses-magic", &[("marker", 1)], &[("part", 1)]);
        uses.requires_capabilities = BTreeSet::from(["magic".to_string()]);
        let problem = CapacityProblem {
            initial_inventory: BTreeMap::from([("ore".to_string(), 1)]),
            initial_equipment: BTreeMap::from([("base".to_string(), 1)]),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".to_string(), 1)]),
            recipes: vec![free, uses],
            energy_budget: None,
            equipment_capabilities: BTreeMap::new(),
        };
        assert!(matches!(solve_capacity_exact(&problem, 1000), CapacityOutcome::Infeasible));
    }
    #[test]
    fn irrelevant_recipe_with_unproducible_equipment_does_not_make_problem_infeasible() {
        let mut reachable = recipe("reachable", &[("ore", 1)], &[("part", 1)]);
        reachable.energy_j = 1.0;
        let mut irrelevant = recipe("irrelevant", &[("ore", 1)], &[("junk", 1)]);
        irrelevant.equipment_requirement = BTreeMap::from([("nonexistent".into(), 1)]);
        let problem = CapacityProblem {
            initial_inventory: BTreeMap::from([("ore".to_string(), 1)]),
            initial_equipment: BTreeMap::new(),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".to_string(), 1)]),
            recipes: vec![irrelevant, reachable],
            energy_budget: None,
            equipment_capabilities: BTreeMap::new(),
        };
        assert!(matches!(solve_capacity_exact(&problem, 100), CapacityOutcome::Optimal { .. }));
    }
    #[test]
    fn capability_grant_requires_provider_kind_binding() {
        let mut make = recipe("make-magic-machine", &[("ore", 1)], &[]);
        make.equipment_output = BTreeMap::from([("magic-machine".into(), 1)]);
        make.grants_capabilities = BTreeSet::from(["magic".to_string()]);
        let mut uses = recipe("uses-magic", &[], &[("part", 1)]);
        uses.requires_capabilities = BTreeSet::from(["magic".to_string()]);
        let mut problem = CapacityProblem {
            initial_inventory: BTreeMap::from([("ore".to_string(), 1)]),
            initial_equipment: BTreeMap::new(),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".to_string(), 1)]),
            recipes: vec![make, uses],
            energy_budget: None,
            equipment_capabilities: BTreeMap::new(),
        };
        // Recipe claims magic but the produced kind is not bound to it.
        assert_eq!(solve_capacity_exact(&problem, 1000), CapacityOutcome::Infeasible);
        problem.equipment_capabilities.insert("magic-machine".into(), BTreeSet::from(["magic".to_string()]));
        assert!(matches!(solve_capacity_exact(&problem, 1000), CapacityOutcome::Optimal { .. }));
    }
}
