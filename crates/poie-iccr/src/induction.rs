// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: explicit-state inductive invariant check over a bounded
//! integer abstraction. This is stronger than deterministic simulation but
//! still bounded: a cap truncation or state-limit hit is reported as
//! incomplete, never as a proof.

use crate::model::Hypergraph;
use crate::sustainability::Invariants;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InductiveReport {
    pub states_explored: u64,
    pub invariant_holds: bool,
    pub closed_under_bounded_successors: bool,
    pub truncated_at_cap: bool,
    pub limit_hit: bool,
    pub violating_state: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct AbstractState {
    inventory: BTreeMap<String, u64>,
    health: Vec<i64>,
    verified: Vec<bool>,
}

fn key(state: &AbstractState) -> String {
    format!("{:?}|{:?}|{:?}", state.inventory, state.health, state.verified)
}

fn capabilities(graph: &Hypergraph, state: &AbstractState) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (index, instance) in graph.equipment.iter().enumerate() {
        if index >= state.verified.len() || !state.verified[index] {
            continue;
        }
        let Some(kind) = graph.equipment_types.get(&instance.kind) else { continue };
        if state.health[index] as f64 / 10.0 + 1e-9 >= kind.min_health {
            out.extend(kind.capabilities.iter().cloned());
        }
    }
    out
}

fn holds(graph: &Hypergraph, state: &AbstractState, invariants: &Invariants) -> bool {
    let caps = capabilities(graph, state);
    if !invariants.required_capabilities.is_subset(&caps) {
        return false;
    }
    for (resource, minimum) in &invariants.min_inventory {
        if *minimum > 0.0 && (state.inventory.get(resource).copied().unwrap_or(0) as f64) + 1e-9 < *minimum {
            return false;
        }
    }
    for (index, _) in graph.equipment.iter().enumerate() {
        if index < state.verified.len()
            && state.verified[index]
            && (state.health[index] as f64 / 10.0) + 1e-9 < invariants.min_health
        {
            return false;
        }
    }
    true
}

fn initial(graph: &Hypergraph) -> Result<AbstractState, String> {
    let mut inventory = BTreeMap::new();
    for (resource, amount) in &graph.initial_inventory {
        if (*amount - amount.round()).abs() > 1e-9 || *amount < 0.0 {
            return Err(format!("fractional inventory in bounded abstraction: {resource}"));
        }
        inventory.insert(resource.clone(), amount.round() as u64);
    }
    Ok(AbstractState {
        inventory,
        health: graph.equipment.iter().map(|instance| (instance.health * 10.0).round() as i64).collect(),
        verified: graph.equipment.iter().map(|instance| instance.verified).collect(),
    })
}

fn successors(graph: &Hypergraph, state: &AbstractState, cap: u64) -> Result<(Vec<AbstractState>, bool), ()> {
    let caps = capabilities(graph, state);
    let available: BTreeSet<String> = graph
        .equipment
        .iter()
        .enumerate()
        .filter(|(index, _)| *index < state.verified.len() && state.verified[*index])
        .filter_map(|(index, instance)| {
            let kind = graph.equipment_types.get(&instance.kind)?;
            if (state.health[index] as f64 / 10.0) + 1e-9 >= kind.min_health {
                Some(instance.kind.clone())
            } else {
                None
            }
        })
        .collect();
    let mut out = Vec::new();
    let mut truncated = false;
    for recipe in &graph.recipes {
        if !recipe.requires_capabilities.is_subset(&caps) {
            continue;
        }
        if !recipe.requires_equipment.iter().all(|kind| available.contains(kind)) {
            continue;
        }
        if !recipe.outputs_equipment.is_empty() || !recipe.waste.is_empty() {
            continue;
        }
        let mut next = state.clone();
        let mut applicable = true;
        for input in &recipe.inputs {
            if (input.amount - input.amount.round()).abs() > 1e-9 {
                return Err(());
            }
            let need = input.amount.round() as u64;
            let have = next.inventory.get(&input.resource).copied().unwrap_or(0);
            if have < need {
                applicable = false;
                break;
            }
            next.inventory.insert(input.resource.clone(), have - need);
        }
        if !applicable {
            continue;
        }
        for output in &recipe.outputs {
            if (output.amount - output.amount.round()).abs() > 1e-9 {
                return Err(());
            }
            let amount = output.amount.round() as u64;
            let total = next.inventory.get(&output.resource).copied().unwrap_or(0) + amount;
            if total > cap {
                truncated = true;
                continue;
            }
            next.inventory.insert(output.resource.clone(), total);
        }
        // Wear applies to verified cap-providing equipment.
        for (index, instance) in graph.equipment.iter().enumerate() {
            if index >= next.verified.len() || !next.verified[index] {
                continue;
            }
            let Some(kind) = graph.equipment_types.get(&instance.kind) else { continue };
            if recipe.requires_capabilities.is_subset(&kind.capabilities) && !recipe.requires_capabilities.is_empty() {
                next.health[index] = (next.health[index] - (kind.wear_per_use * 10.0).round() as i64).max(0);
            }
        }
        out.push(next);
    }
    Ok((out, truncated))
}

pub fn check_inductive(
    graph: &Hypergraph,
    invariants: &Invariants,
    cap: u64,
    max_states: u64,
) -> Result<InductiveReport, String> {
    let start = initial(graph)?;
    let start_key = key(&start);
    let mut queue = VecDeque::from([start]);
    let mut seen = BTreeSet::from([start_key]);
    let mut explored = 0u64;
    let mut invariant_holds = true;
    let mut violating = None;
    let mut truncated = false;
    let mut limit_hit = false;
    let mut closed = true;
    while let Some(state) = queue.pop_front() {
        explored += 1;
        if explored > max_states {
            limit_hit = true;
            break;
        }
        if !holds(graph, &state, invariants) {
            invariant_holds = false;
            violating = Some(key(&state));
            break;
        }
        let Ok((next_states, state_truncated)) = successors(graph, &state, cap) else {
            return Err("bounded abstraction does not support fractional or equipment-producing semantics".into());
        };
        if state_truncated {
            truncated = true;
            closed = false;
        }
        for next in next_states {
            let next_key = key(&next);
            if seen.insert(next_key) {
                queue.push_back(next);
            }
        }
    }
    Ok(InductiveReport {
        states_explored: explored,
        invariant_holds,
        closed_under_bounded_successors: closed && !truncated && !limit_hit,
        truncated_at_cap: truncated,
        limit_hit,
        violating_state: violating,
    })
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

    fn graph(wear: f64) -> Hypergraph {
        let mut make = recipe("make", &[("ore", 1.0), ("energy", 1.0)], &[("part", 1.0)]);
        make.requires_capabilities = BTreeSet::from(["stamp".into()]);
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "energy".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: wear,
                },
            )]),
            equipment: vec![EquipmentInstance { id: "p1".into(), kind: "press".into(), health: 1.0, verified: true }],
            recipes: vec![make],
            initial_inventory: BTreeMap::from([("ore".into(), 2.0), ("energy".into(), 2.0)]),
        }
    }

    fn invariants() -> Invariants {
        Invariants {
            required_capabilities: BTreeSet::from(["stamp".into()]),
            min_inventory: BTreeMap::from([("energy".to_string(), 0.0)]),
            min_health: 0.2,
        }
    }

    #[test]
    fn safe_bounded_system_holds_invariant() {
        let report = check_inductive(&graph(0.0), &invariants(), 10, 10_000).unwrap();
        assert!(report.invariant_holds);
        assert!(report.closed_under_bounded_successors);
    }

    #[test]
    fn wear_violation_is_found() {
        let report = check_inductive(&graph(0.5), &invariants(), 10, 10_000).unwrap();
        assert!(!report.invariant_holds);
        assert!(report.violating_state.is_some());
    }

    #[test]
    fn cap_truncation_is_not_a_proof() {
        let report = check_inductive(&graph(0.0), &invariants(), 1, 10_000).unwrap();
        assert!(report.truncated_at_cap);
        assert!(!report.closed_under_bounded_successors);
    }

    #[test]
    fn state_limit_is_not_a_proof() {
        let report = check_inductive(&graph(0.0), &invariants(), 100, 1).unwrap();
        assert!(report.limit_hit);
        assert!(!report.closed_under_bounded_successors);
    }
}
