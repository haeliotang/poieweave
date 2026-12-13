// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::bench::chain_graph;
use poie_iccr::exact_plan::{exact_plan, ExactOutcome};
use std::collections::BTreeMap;

#[test]
fn infeasible_is_distinct_from_search_limit() {
    let graph = chain_graph(4);
    let missing = exact_plan(&graph, &BTreeMap::from([("unproducible".to_string(), 1)]), 2, 10_000);
    assert!(matches!(missing, ExactOutcome::Infeasible), "{missing:?}");
    // With only one state of budget the search stops before proving infeasibility.
    let starved = exact_plan(&graph, &BTreeMap::from([("unproducible".to_string(), 1)]), 2, 1);
    assert!(matches!(starved, ExactOutcome::SearchLimit { .. }), "{starved:?}");
}

#[test]
fn search_limit_boundary_is_reported() {
    let graph = chain_graph(8);
    let target = BTreeMap::from([("r7".to_string(), 1)]);
    let limited = exact_plan(&graph, &target, 2, 1);
    assert!(matches!(limited, ExactOutcome::SearchLimit { .. }), "{limited:?}");
    let solved = exact_plan(&graph, &target, 2, 100_000);
    match solved {
        ExactOutcome::Optimal { cost, .. } => assert_eq!(cost, 8),
        other => panic!("expected optimal, got {other:?}"),
    }
}

#[test]
fn chain_optimal_cost_matches_lower_bound() {
    for nodes in [4usize, 8, 12] {
        let graph = chain_graph(nodes);
        let outcome = exact_plan(&graph, &BTreeMap::from([(format!("r{}", nodes - 1), 1)]), 2, 100_000);
        match outcome {
            ExactOutcome::Optimal { cost, .. } => assert_eq!(cost as usize, nodes),
            other => panic!("nodes {nodes}: {other:?}"),
        }
    }
}
