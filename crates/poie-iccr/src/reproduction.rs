// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 semantic core: multi-cycle recursive production with equipment
//! manufacturing, commissioning/verification, wear and finite inventory.
//!
//! This runtime is intentionally small and deterministic. It is not yet wired
//! into the canonical FMI event engine; that bridge is a separate slice.

use crate::model::{EquipmentInstance, Hypergraph, Recipe};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuntimeState {
    pub cycle: u32,
    pub inventory: BTreeMap<String, f64>,
    pub equipment: Vec<EquipmentInstance>,
    pub firings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CycleRecord {
    pub cycle: u32,
    pub firings: Vec<String>,
    pub inventory_after: BTreeMap<String, f64>,
    pub equipment_after: Vec<EquipmentInstance>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReproductionRun {
    pub cycles: Vec<CycleRecord>,
    pub final_state: RuntimeState,
}

impl Hypergraph {
    fn verified_equipment(&self, state: &RuntimeState) -> Vec<usize> {
        state
            .equipment
            .iter()
            .enumerate()
            .filter(|(_, instance)| {
                instance.verified
                    && self
                        .equipment_types
                        .get(&instance.kind)
                        .is_some_and(|kind| instance.health + 1e-9 >= kind.min_health)
            })
            .map(|(index, _)| index)
            .collect()
    }
}

fn capabilities(graph: &Hypergraph, state: &RuntimeState) -> BTreeSet<String> {
    let mut capabilities = BTreeSet::new();
    for index in graph.verified_equipment(state) {
        let kind = &state.equipment[index].kind;
        if let Some(definition) = graph.equipment_types.get(kind) {
            capabilities.extend(definition.capabilities.iter().cloned());
        }
    }
    capabilities
}

fn available_equipment(graph: &Hypergraph, state: &RuntimeState) -> BTreeSet<String> {
    graph.verified_equipment(state).iter().map(|index| state.equipment[*index].kind.clone()).collect()
}

fn can_apply(
    recipe: &Recipe,
    state: &RuntimeState,
    capabilities: &BTreeSet<String>,
    equipment: &BTreeSet<String>,
) -> bool {
    recipe.requires_capabilities.is_subset(capabilities)
        && recipe.requires_equipment.iter().all(|kind| equipment.contains(kind))
        && recipe
            .inputs
            .iter()
            .all(|input| state.inventory.get(&input.resource).copied().unwrap_or(0.0) + 1e-9 >= input.amount)
}

fn apply_recipe(graph: &Hypergraph, recipe: &Recipe, state: &mut RuntimeState) {
    for input in &recipe.inputs {
        *state.inventory.entry(input.resource.clone()).or_insert(0.0) -= input.amount;
    }
    for output in recipe.outputs.iter().chain(recipe.waste.iter()) {
        *state.inventory.entry(output.resource.clone()).or_insert(0.0) += output.amount;
    }
    for output in &recipe.outputs_equipment {
        for _ in 0..output.count {
            let health =
                graph.equipment_types.get(&output.kind).map(|kind| kind.initial_health.max(1.0)).unwrap_or(1.0);
            state.equipment.push(EquipmentInstance {
                id: format!("{}-{}-{}", recipe.id, state.cycle, state.equipment.len()),
                kind: output.kind.clone(),
                health,
                verified: output.verified_on_completion,
            });
        }
    }
    // Wear applies to verified equipment providing the recipe's capabilities.
    for index in graph.verified_equipment(state) {
        let kind = state.equipment[index].kind.clone();
        let Some(definition) = graph.equipment_types.get(&kind) else { continue };
        if recipe.requires_capabilities.is_subset(&definition.capabilities) && !recipe.requires_capabilities.is_empty()
        {
            state.equipment[index].health = (state.equipment[index].health - definition.wear_per_use).max(0.0);
        }
    }
    state.firings.push(recipe.id.clone());
}

/// Marks one equipment instance failed. Failure is state change only; capability
/// is recomputed from remaining verified healthy equipment.
pub fn fail_equipment(state: &mut crate::reproduction::RuntimeState, id: &str) -> bool {
    for instance in &mut state.equipment {
        if instance.id == id {
            instance.health = 0.0;
            instance.verified = false;
            return true;
        }
    }
    false
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecoveryEvent {
    pub cycle: u32,
    pub recipe: String,
}

/// Deterministic recovery policy: after each cycle, if a required capability is
/// missing, apply the first legal recipe that outputs verified equipment. If no
/// such recipe is legal the capability remains lost and no event is recorded.
pub fn run_with_recovery(
    graph: &Hypergraph,
    start: &RuntimeState,
    cycles: u32,
    max_firings: u32,
    required: &BTreeSet<String>,
) -> (ReproductionRun, Vec<RecoveryEvent>) {
    let mut state = start.clone();
    let mut records = Vec::new();
    let mut recoveries = Vec::new();
    // Normal production cycles exclude commissioning/replacement recipes; the
    // recovery phase applies them explicitly when capability is missing.
    let mut normal = graph.clone();
    normal.recipes.retain(|recipe| !recipe.outputs_equipment.iter().any(|output| output.verified_on_completion));
    for _ in 0..cycles {
        let run = run_cycles(&normal, &state, 1, max_firings);
        state = run.final_state;
        let caps = capabilities(graph, &state);
        if !required.is_subset(&caps) {
            let equipment = available_equipment(graph, &state);
            if let Some(recipe) = graph.recipes.iter().find(|recipe| {
                recipe.outputs_equipment.iter().any(|output| output.verified_on_completion)
                    && can_apply(recipe, &state, &caps, &equipment)
            }) {
                apply_recipe(graph, recipe, &mut state);
                recoveries.push(RecoveryEvent { cycle: state.cycle, recipe: recipe.id.clone() });
            }
        }
        records.push(CycleRecord {
            cycle: state.cycle,
            firings: state.firings.clone(),
            inventory_after: state.inventory.clone(),
            equipment_after: state.equipment.clone(),
        });
    }
    (ReproductionRun { cycles: records, final_state: state }, recoveries)
}

pub fn initial_state(graph: &Hypergraph) -> RuntimeState {
    RuntimeState {
        cycle: 0,
        inventory: graph.initial_inventory.clone(),
        equipment: graph.equipment.clone(),
        firings: Vec::new(),
    }
}

/// Runs `cycles` production cycles. Within a cycle, recipes are applied in
/// declaration order until a fixed point or `max_firings` is reached. Equipment
/// manufactured without `verified_on_completion` grants no capability until a
/// commissioning recipe produces a verified instance.
pub fn run_cycles(graph: &Hypergraph, start: &RuntimeState, cycles: u32, max_firings: u32) -> ReproductionRun {
    let mut state = start.clone();
    let mut records = Vec::new();
    for _ in 0..cycles {
        state.cycle += 1;
        state.firings.clear();
        let mut count = 0u32;
        loop {
            let mut progressed = false;
            for recipe in &graph.recipes {
                let caps = capabilities(graph, &state);
                let equipment = available_equipment(graph, &state);
                if can_apply(recipe, &state, &caps, &equipment) {
                    apply_recipe(graph, recipe, &mut state);
                    count += 1;
                    progressed = true;
                    if count >= max_firings {
                        break;
                    }
                }
            }
            if !progressed || count >= max_firings {
                break;
            }
        }
        records.push(CycleRecord {
            cycle: state.cycle,
            firings: state.firings.clone(),
            inventory_after: state.inventory.clone(),
            equipment_after: state.equipment.clone(),
        });
    }
    ReproductionRun { cycles: records, final_state: state }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AssetOutput, EquipmentType, Quantity};

    fn press() -> EquipmentType {
        EquipmentType {
            id: "press".into(),
            capabilities: BTreeSet::from(["stamp".into()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.1,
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

    fn bootstrap_press(id: &str) -> EquipmentInstance {
        EquipmentInstance { id: id.into(), kind: "press".into(), health: 1.0, verified: true }
    }

    fn graph() -> Hypergraph {
        let mut make_steel = recipe("make-steel", &[("ore", 1.0)], &[("steel", 1.0)]);
        make_steel.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let mut make_press = recipe("make-press", &[("steel", 2.0)], &[]);
        make_press.outputs_equipment =
            vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: false }];
        let mut commission = recipe("commission-press", &[("steel", 1.0)], &[]);
        commission.outputs_equipment =
            vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "press".into()]),
            equipment_types: BTreeMap::from([("press".into(), press())]),
            equipment: vec![bootstrap_press("bootstrap")],
            recipes: vec![make_steel, make_press, commission],
            initial_inventory: BTreeMap::from([("ore".into(), 20.0)]),
        }
    }

    #[test]
    fn multi_level_recursive_reproduction_builds_verified_equipment() {
        let run = run_cycles(&graph(), &initial_state(&graph()), 2, 16);
        let verified: Vec<_> =
            run.final_state.equipment.iter().filter(|item| item.verified && item.id != "bootstrap").collect();
        assert!(!verified.is_empty(), "commissioned press must be verified");
        assert!(verified.iter().any(|item| item.kind == "press"));
    }

    #[test]
    fn unverified_manufactured_equipment_does_not_grant_capability_alone() {
        let mut graph = graph();
        graph.recipes.retain(|recipe| recipe.id != "commission-press");
        for kind in graph.equipment_types.values_mut() {
            kind.wear_per_use = 0.0;
        }
        let run = run_cycles(&graph, &initial_state(&graph), 1, 16);
        let state = run.final_state;
        let manufactured = state.equipment.iter().find(|item| item.id != "bootstrap").expect("manufactured press");
        assert!(!manufactured.verified);
        assert!(capabilities(&graph, &state).contains("stamp"), "bootstrap press still provides capability");
    }

    #[test]
    fn wear_can_remove_capability() {
        let mut graph = graph();
        let mut bootstrap = bootstrap_press("bootstrap");
        bootstrap.health = 0.25;
        graph.equipment = vec![bootstrap];
        let run = run_cycles(&graph, &initial_state(&graph), 4, 16);
        assert!(
            !run.final_state.equipment[0].verified
                || run.final_state.equipment[0].health < 0.2
                || !capabilities(&graph, &run.final_state).contains("stamp")
        );
    }

    #[test]
    fn finite_inventory_cannot_reproduce_indefinitely() {
        let mut graph = graph();
        graph.initial_inventory = BTreeMap::from([("ore".into(), 3.0)]);
        let run = run_cycles(&graph, &initial_state(&graph), 6, 16);
        let ore = run.final_state.inventory.get("ore").copied().unwrap_or(0.0);
        assert!(ore <= 1e-9, "ore must be exhausted");
        assert!(run.cycles.iter().all(|cycle| !cycle.firings.is_empty() || cycle.cycle > 1));
    }

    #[test]
    fn failed_capability_can_be_restored_by_replacement() {
        let mut graph = graph();
        graph.recipes.retain(|recipe| recipe.id == "commission-press");
        graph.initial_inventory.insert("steel".into(), 1.0);
        let mut state = initial_state(&graph);
        let bootstrap = state.equipment[0].id.clone();
        assert!(fail_equipment(&mut state, &bootstrap));
        assert!(!capabilities(&graph, &state).contains("stamp"));
        // Replacement/commissioning recipe produces a verified press without
        // converting graph reachability directly into capability.
        let run = run_cycles(&graph, &state, 1, 8);
        assert!(run.final_state.equipment.iter().any(|instance| instance.verified && instance.kind == "press"));
    }

    #[test]
    fn recovery_policy_restores_missing_capability() {
        let mut graph = graph();
        graph.recipes.retain(|recipe| recipe.id == "commission-press");
        graph.initial_inventory.insert("steel".into(), 2.0);
        let mut state = initial_state(&graph);
        let bootstrap = state.equipment[0].id.clone();
        assert!(fail_equipment(&mut state, &bootstrap));
        let required = BTreeSet::from(["stamp".to_string()]);
        let (run, recoveries) = run_with_recovery(&graph, &state, 2, 4, &required);
        assert_eq!(recoveries.len(), 1, "one replacement event expected");
        assert!(recoveries[0].recipe == "commission-press");
        assert!(capabilities(&graph, &run.final_state).contains("stamp"));
    }
}
