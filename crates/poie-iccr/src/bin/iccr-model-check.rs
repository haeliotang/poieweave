// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8: validate a user-supplied industrial model and emit a
//! machine-readable canonical summary.
use poie_ontology::model::{Model, MODEL_SCHEMA};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct Summary {
    schema: String,
    name: String,
    resources: usize,
    assets: usize,
    processes: usize,
    services: usize,
    lots: usize,
    native_semantics: bool,
    capability_authorizations: usize,
    process_accepted_qualities: usize,
    process_capacity_required: usize,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = match args.next() {
        Some(path) => path,
        None => {
            eprintln!("usage: iccr-model-check <model.toml>");
            std::process::exit(2);
        }
    };
    let model = match Model::load(Path::new(&path)) {
        Ok(model) => model,
        Err(error) => {
            eprintln!("invalid model: {error}");
            std::process::exit(1);
        }
    };
    let summary = Summary {
        schema: MODEL_SCHEMA.to_string(),
        name: model.name.clone(),
        resources: model.resources.len(),
        assets: model.assets.len(),
        processes: model.processes.len(),
        services: model.services.len(),
        lots: model.lots.len(),
        native_semantics: model.native_semantics,
        capability_authorizations: model.capability_authorizations.len(),
        process_accepted_qualities: model.process_accepted_qualities.len(),
        process_capacity_required: model.process_capacity_required.len(),
    };
    println!("{}", serde_json::to_string_pretty(&summary).expect("json"));
}
