// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::model::Hypergraph;
use poie_iccr::report::{build_report, ReportConfig};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    graph: Hypergraph,
    #[serde(default)]
    config: ReportConfig,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args.get(1) else {
        eprintln!("usage: iccr-certificate <case.json>");
        std::process::exit(2);
    };
    let bytes = std::fs::read(path).unwrap_or_else(|error| {
        eprintln!("read failed: {error}");
        std::process::exit(2);
    });
    let case: Case = serde_json::from_slice(&bytes).unwrap_or_else(|error| {
        eprintln!("parse failed: {error}");
        std::process::exit(2);
    });
    case.graph.validate().unwrap_or_else(|error| {
        eprintln!("invalid graph: {error:?}");
        std::process::exit(1);
    });
    // The certificate hashes the exact case file bytes so an external checker
    // can recompute it without reproducing Rust's JSON serialization.
    let report = build_report(&case.graph, &bytes, &case.config);
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
