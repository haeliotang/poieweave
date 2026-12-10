// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Minimal ICCR CLI: reads one JSON case and prints closure, executable and
//! bootstrap results as JSON. Used by the independent-oracle cross-check.

use poie_iccr::bootstrap::{minimal_bootstraps, BootstrapCandidate};
use poie_iccr::closure::{closure, executable_closure};
use poie_iccr::Hypergraph;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Deserialize)]
struct Case {
    graph: Hypergraph,
    target_capabilities: Vec<String>,
    #[serde(default)]
    candidates: Vec<BootstrapCandidate>,
    #[serde(default = "default_subsets")]
    max_subsets: u64,
    #[serde(default = "default_iterations")]
    max_iterations: u32,
}

fn default_subsets() -> u64 {
    1_000_000
}
fn default_iterations() -> u32 {
    64
}

#[derive(Debug, Serialize)]
struct Output {
    closure: poie_iccr::ClosureReport,
    executable: poie_iccr::ExecutableReport,
    bootstraps: Option<Vec<Vec<String>>>,
    bootstrap_search_limit: Option<u64>,
    validation_ok: bool,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| {
        eprintln!("usage: iccr-cli <case.json>");
        std::process::exit(2);
    });
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        eprintln!("read failed: {error}");
        std::process::exit(2);
    });
    let case: Case = serde_json::from_str(&raw).unwrap_or_else(|error| {
        eprintln!("parse failed: {error}");
        std::process::exit(2);
    });
    let validation_ok = case.graph.validate().is_ok();
    let structural = closure(&case.graph);
    let executable = executable_closure(&case.graph, case.max_iterations);
    let target: BTreeSet<String> = case.target_capabilities.iter().cloned().collect();
    let (bootstraps, limit) = match minimal_bootstraps(&case.graph, &target, &case.candidates, case.max_subsets) {
        Ok(report) => (Some(report.solutions.into_iter().map(|solution| solution.candidate_ids).collect()), None),
        Err(poie_iccr::BootstrapError::SearchLimit { limit }) => (None, Some(limit)),
        Err(error) => {
            eprintln!("bootstrap error: {error:?}");
            std::process::exit(2);
        }
    };
    let output = Output { closure: structural, executable, bootstraps, bootstrap_search_limit: limit, validation_ok };
    println!("{}", serde_json::to_string(&output).unwrap());
}
