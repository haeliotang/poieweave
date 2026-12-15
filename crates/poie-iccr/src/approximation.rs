// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 8 slice: compare the greedy closure planner against the exact baseline
//! and report optimality gap and unresolved (SearchLimit) outcomes.

use crate::exact_plan::{exact_plan, ExactOutcome};
use crate::model::Hypergraph;
use crate::production_plan::plan_production_from;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OptimalityGap {
    pub greedy_cost: Option<u64>,
    pub exact_cost: Option<u32>,
    pub absolute_gap: Option<i64>,
    pub relative_gap: Option<f64>,
    pub exact_outcome: String,
    pub unresolved: bool,
}

pub fn measure_gap(graph: &Hypergraph, target: &str, max_runs: u64, budget: u64) -> OptimalityGap {
    let targets = BTreeMap::from([(target.to_string(), 1)]);
    let greedy = plan_production_from(graph, &targets, max_runs, None, None);
    let greedy_cost = greedy.as_ref().ok().map(|steps| steps.iter().map(|step| step.runs).sum::<u64>());
    match exact_plan(graph, &targets, max_runs as u32, budget) {
        ExactOutcome::Optimal { cost, .. } => {
            let absolute_gap = greedy_cost.map(|greedy| greedy as i64 - cost as i64);
            let relative_gap = absolute_gap.map(|gap| gap as f64 / cost.max(1) as f64);
            OptimalityGap {
                greedy_cost,
                exact_cost: Some(cost),
                absolute_gap,
                relative_gap,
                exact_outcome: "optimal".into(),
                unresolved: false,
            }
        }
        ExactOutcome::Feasible { cost, .. } => OptimalityGap {
            greedy_cost,
            exact_cost: Some(cost),
            absolute_gap: None,
            relative_gap: None,
            exact_outcome: "feasible_only".into(),
            unresolved: false,
        },
        ExactOutcome::Infeasible => OptimalityGap {
            greedy_cost,
            exact_cost: None,
            absolute_gap: None,
            relative_gap: None,
            exact_outcome: "infeasible".into(),
            unresolved: false,
        },
        ExactOutcome::SearchLimit { explored } => OptimalityGap {
            greedy_cost,
            exact_cost: None,
            absolute_gap: None,
            relative_gap: None,
            exact_outcome: format!("search_limit:{explored}"),
            unresolved: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::chain_graph;

    #[test]
    fn chain_graph_gap_is_zero() {
        let graph = chain_graph(4);
        let report = measure_gap(&graph, "r3", 8, 100_000);
        assert_eq!(report.exact_outcome, "optimal");
        assert_eq!(report.greedy_cost, Some(4));
        assert_eq!(report.exact_cost, Some(4));
        assert_eq!(report.absolute_gap, Some(0));
        assert_eq!(report.relative_gap, Some(0.0));
    }

    #[test]
    fn greedy_suboptimality_is_measured() {
        let deep = |id: &str, input: &str, output: &str| crate::model::Recipe {
            id: id.into(),
            inputs: vec![crate::model::Quantity { resource: input.into(), amount: 1.0 }],
            outputs: vec![crate::model::Quantity { resource: output.into(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: std::collections::BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        };
        let graph = Hypergraph {
            resources: ["ore", "a", "b", "x"].iter().map(|value| value.to_string()).collect(),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![
                deep("deep-x", "a", "x"),
                deep("deep-a", "b", "a"),
                deep("deep-b", "ore", "b"),
                deep("short-x", "ore", "x"),
            ],
            initial_inventory: BTreeMap::from([("ore".to_string(), 10.0)]),
        };
        let report = measure_gap(&graph, "x", 8, 100_000);
        assert_eq!(report.exact_outcome, "optimal");
        assert_eq!(report.greedy_cost, Some(3));
        assert_eq!(report.exact_cost, Some(1));
        assert_eq!(report.absolute_gap, Some(2));
        assert!(report.relative_gap.unwrap_or(0.0) > 0.0);
    }

    #[test]
    fn scale_gap_diagnostics_record_resolution() {
        for nodes in [16usize, 64, 256] {
            let graph = chain_graph(nodes);
            let target = format!("r{}", nodes - 1);
            let report = measure_gap(&graph, &target, nodes as u64 + 2, 50_000);
            assert_eq!(report.greedy_cost, Some(nodes as u64), "nodes {nodes}: {report:?}");
            match report.exact_outcome.as_str() {
                "optimal" => {
                    assert_eq!(report.exact_cost, Some(nodes as u32));
                    assert_eq!(report.absolute_gap, Some(0));
                    assert!(!report.unresolved);
                }
                outcome if outcome.starts_with("search_limit") => {
                    assert!(report.unresolved);
                    assert_eq!(report.exact_cost, None);
                }
                other => panic!("nodes {nodes}: unexpected outcome {other}"),
            }
        }
    }

    #[test]
    fn budget_exhaustion_is_reported_as_unresolved() {
        let graph = chain_graph(8);
        let report = measure_gap(&graph, "r7", 2, 1);
        assert!(report.unresolved);
        assert!(report.exact_outcome.starts_with("search_limit"));
    }
}
