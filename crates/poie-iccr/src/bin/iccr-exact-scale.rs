// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8 exact-search state diagnostic.
use poie_iccr::bench::chain_graph;
use poie_iccr::exact_plan::{exact_plan, ExactOutcome};
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Serialize)]
struct Point {
    nodes: usize,
    outcome: String,
    cost: Option<u32>,
    explored: Option<u64>,
    elapsed_ms: f64,
}

fn main() {
    let budget = 100_000u64;
    let points: Vec<Point> = [4usize, 8, 12, 16]
        .iter()
        .map(|nodes| {
            let graph = chain_graph(*nodes);
            let target = format!("r{}", nodes - 1);
            let start = Instant::now();
            let outcome = exact_plan(&graph, &BTreeMap::from([(target, 1)]), 3, budget);
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            let (label, cost, explored) = match outcome {
                ExactOutcome::Optimal { cost, .. } => ("optimal".to_string(), Some(cost), None),
                ExactOutcome::Feasible { cost, .. } => ("feasible".to_string(), Some(cost), None),
                ExactOutcome::Infeasible => ("infeasible".to_string(), None, None),
                ExactOutcome::SearchLimit { explored } => ("search_limit".to_string(), None, Some(explored)),
            };
            Point { nodes: *nodes, outcome: label, cost, explored, elapsed_ms }
        })
        .collect();
    println!("{}", serde_json::to_string_pretty(&points).unwrap());
}
