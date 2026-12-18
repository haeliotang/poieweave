// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 6 scale gradient: parameterized production chains and structural
//! closure measurement. Scale results are diagnostics; they never substitute
//! for correctness tests.

use crate::closure::closure;
use crate::model::{EquipmentInstance, EquipmentType, Hypergraph, Quantity, Recipe};
use crate::production_plan::{plan_production, PlanError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScalePoint {
    pub nodes: usize,
    pub recipes: usize,
    pub elapsed_ms: f64,
    pub producible_resources: usize,
    pub blocked_recipes: usize,
}

/// Builds a deterministic chain `ore -> r1 -> ... -> rN` where every recipe
/// requires one shared capability and one verified machine. This is a stress
/// generator, not a realistic industry model.
pub fn chain_graph(nodes: usize) -> Hypergraph {
    let mut resources = BTreeSet::from(["ore".to_string()]);
    let mut recipes = Vec::new();
    let mut previous = "ore".to_string();
    for index in 0..nodes {
        let next = format!("r{index}");
        resources.insert(next.clone());
        let mut recipe = Recipe {
            id: format!("make-r{index}"),
            inputs: vec![Quantity { resource: previous.clone(), amount: 1.0 }],
            outputs: vec![Quantity { resource: next.clone(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::from(["make".to_string()]),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        };
        if index % 3 == 0 {
            recipe.waste = vec![Quantity { resource: previous.clone(), amount: 0.0 }];
        }
        recipes.push(recipe);
        previous = next;
    }
    let machine = EquipmentType {
        id: "machine".into(),
        capabilities: BTreeSet::from(["make".to_string()]),
        initial_health: 1.0,
        min_health: 0.2,
        wear_per_use: 0.0,
    };
    Hypergraph {
        resources,
        equipment_types: BTreeMap::from([("machine".to_string(), machine)]),
        equipment: vec![EquipmentInstance { id: "m1".into(), kind: "machine".into(), health: 1.0, verified: true }],
        recipes,
        initial_inventory: BTreeMap::from([("ore".to_string(), 1.0)]),
    }
}

pub fn measure_scale(nodes: usize) -> ScalePoint {
    let graph = chain_graph(nodes);
    let start = Instant::now();
    let report = closure(&graph);
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    ScalePoint {
        nodes,
        recipes: graph.recipes.len(),
        elapsed_ms,
        producible_resources: report.producible_resources.len(),
        blocked_recipes: report.blocked.len(),
    }
}

pub fn sweep(sizes: &[usize]) -> Vec<ScalePoint> {
    sizes.iter().map(|size| measure_scale(*size)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_has_requested_node_count() {
        for nodes in [16, 64, 256, 1024] {
            let graph = chain_graph(nodes);
            assert_eq!(graph.recipes.len(), nodes);
            assert_eq!(graph.resources.len(), nodes + 1);
            graph.validate().unwrap();
        }
    }

    #[test]
    fn closure_reaches_chain_tail_at_scale() {
        for nodes in [16, 64, 256, 1024] {
            let point = measure_scale(nodes);
            assert_eq!(point.blocked_recipes, 0);
            assert_eq!(point.producible_resources, nodes + 1);
            assert!(point.elapsed_ms < 60_000.0, "closure too slow at {nodes}: {} ms", point.elapsed_ms);
        }
    }

    #[test]
    fn sweep_is_deterministic() {
        let left = sweep(&[16, 64]);
        let right = sweep(&[16, 64]);
        let shape = |points: &[ScalePoint]| {
            points
                .iter()
                .map(|point| (point.nodes, point.recipes, point.producible_resources, point.blocked_recipes))
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(&left), shape(&right));
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanScalePoint {
    pub nodes: usize,
    pub steps: usize,
    pub elapsed_ms: f64,
    pub error: Option<String>,
}

pub fn measure_plan_scale(nodes: usize) -> PlanScalePoint {
    // The recursive first-feasible planner uses one stack frame per level;
    // run deep planning on a dedicated large stack so scale diagnostics do not
    // fail for stack-size reasons unrelated to the algorithm.
    std::thread::Builder::new()
        .stack_size(128 * 1024 * 1024)
        .spawn(move || {
            let graph = chain_graph(nodes);
            let target = BTreeMap::from([(format!("r{}", nodes.saturating_sub(1)), 1u64)]);
            let start = Instant::now();
            let result = plan_production(&graph, &target, (nodes as u64) * 4 + 64);
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            match result {
                Ok(steps) => PlanScalePoint { nodes, steps: steps.len(), elapsed_ms, error: None },
                Err(error) => PlanScalePoint {
                    nodes,
                    steps: 0,
                    elapsed_ms,
                    error: Some(match error {
                        PlanError::Unreachable(value) => format!("unreachable:{value}"),
                        PlanError::Unauthorized(value) => format!("unauthorized:{value}"),
                        PlanError::Cycle(value) => format!("cycle:{value}"),
                        PlanError::SearchLimit { steps } => format!("search_limit:{steps}"),
                        PlanError::UnsupportedAmount(value) => format!("unsupported_amount:{value}"),
                    }),
                },
            }
        })
        .expect("planning thread")
        .join()
        .expect("planning thread panicked")
}

#[cfg(test)]
mod plan_tests {
    use super::*;

    #[test]
    fn planning_scale_points_are_exact() {
        for nodes in [16usize, 64, 256, 1024] {
            let point = measure_plan_scale(nodes);
            assert!(point.error.is_none(), "{point:?}");
            assert_eq!(point.steps, nodes);
            assert!(point.elapsed_ms < 60_000.0, "{point:?}");
        }
    }
}
