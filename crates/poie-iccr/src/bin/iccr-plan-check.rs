// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8: plan a target from a user-authored canonical model.
use poie_iccr::model::{Hypergraph, Quantity, Recipe};
use poie_iccr::production_plan::plan_production_from;
use poie_ontology::model::{AssetStatus, Model};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
struct Step {
    recipe: String,
    runs: u64,
}

fn graph_from_model(model: &Model) -> Hypergraph {
    let resources: BTreeSet<String> = model
        .resources
        .keys()
        .cloned()
        .chain(model.processes.iter().flat_map(|process| {
            process
                .inputs
                .iter()
                .map(|flow| flow.resource.clone())
                .chain(process.outputs.iter().map(|flow| flow.resource.clone()))
        }))
        .collect();
    let recipes: Vec<Recipe> = model
        .processes
        .iter()
        .map(|process| Recipe {
            id: process.id.clone(),
            inputs: process
                .inputs
                .iter()
                .map(|flow| Quantity { resource: flow.resource.clone(), amount: flow.si })
                .collect(),
            outputs: process
                .outputs
                .iter()
                .map(|flow| Quantity { resource: flow.resource.clone(), amount: flow.si })
                .collect(),
            outputs_equipment: vec![],
            requires_capabilities: process.requires_capabilities.iter().cloned().collect(),
            requires_equipment: vec![],
            duration_s: process.duration_s.unwrap_or(1.0),
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        })
        .collect();
    let mut equipment_types: BTreeMap<String, poie_iccr::model::EquipmentType> = BTreeMap::new();
    let mut equipment = Vec::new();
    for asset in model.assets.values().filter(|asset| asset.status == AssetStatus::Available) {
        let capabilities: BTreeSet<String> = asset.provides.iter().cloned().collect();
        equipment_types
            .entry(asset.kind.clone())
            .or_insert_with(|| poie_iccr::model::EquipmentType {
                id: asset.kind.clone(),
                capabilities: BTreeSet::new(),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            })
            .capabilities
            .extend(capabilities.clone());
        equipment.push(poie_iccr::model::EquipmentInstance {
            id: asset.id.clone(),
            kind: asset.kind.clone(),
            health: 1.0,
            verified: true,
        });
    }
    let initial_inventory = model
        .lots
        .iter()
        .filter(|lot| lot.quality == poie_ontology::model::LotQuality::Accepted && lot.si > 0.0)
        .fold(BTreeMap::new(), |mut inventory, lot| {
            *inventory.entry(lot.resource.clone()).or_insert(0.0) += lot.si;
            inventory
        });
    Hypergraph { resources, equipment_types, equipment, recipes, initial_inventory }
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
    let available: BTreeSet<String> = model
        .assets
        .values()
        .filter(|asset| asset.status == AssetStatus::Available)
        .map(|asset| asset.kind.clone())
        .collect();
    let targets = BTreeMap::from([(target.clone(), 1)]);
    match plan_production_from(&graph, &targets, 8, Some(&graph.initial_inventory), Some(&available)) {
        Ok(steps) => {
            let steps: Vec<Step> =
                steps.into_iter().map(|step| Step { recipe: step.recipe, runs: step.runs }).collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({"feasible": true, "steps": steps})).unwrap()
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
