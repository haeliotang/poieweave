// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8: plan a target from a user-authored canonical model.
use poie_iccr::model_graph::{available_equipment_kinds, graph_from_model};
use poie_iccr::production_plan::plan_production_from;
use poie_ontology::model::Model;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Step {
    recipe: String,
    runs: u64,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(path), Some(target)) = (args.next(), args.next()) else {
        eprintln!("usage: iccr-plan-check <model.toml> <target-resource>");
        std::process::exit(2);
    };
    let model = match Model::load(std::path::Path::new(&path)) {
        Ok(model) => model,
        Err(error) => {
            eprintln!("invalid model: {error}");
            std::process::exit(1);
        }
    };
    let graph = graph_from_model(&model);
    let available = available_equipment_kinds(&model);
    let targets = BTreeMap::from([(target.clone(), 1)]);
    match plan_production_from(&graph, &targets, 8, Some(&graph.initial_inventory), Some(&available)) {
        Ok(steps) => {
            let steps: Vec<Step> =
                steps.into_iter().map(|step| Step { recipe: step.recipe, runs: step.runs }).collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({"feasible": true, "planning_only": true, "execution_verified": false, "steps": steps})).unwrap()
            );
        }
        Err(error) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({"feasible": false, "error": format!("{error:?}")}))
                    .unwrap()
            );
            std::process::exit(1);
        }
    }
}
