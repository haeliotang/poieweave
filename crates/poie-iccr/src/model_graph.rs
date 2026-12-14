// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 8 slice: convert a user-authored canonical [`Model`] into the ICCR
//! production hypergraph and derive explicit canonical tasks from a plan.

use crate::model::{EquipmentInstance, EquipmentType, Hypergraph, Quantity, Recipe};
use poie_ontology::model::{AssetStatus, LotQuality, Model};
use std::collections::{BTreeMap, BTreeSet};

pub fn graph_from_model(model: &Model) -> Hypergraph {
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
            outputs_equipment: Vec::new(),
            requires_capabilities: process.requires_capabilities.iter().cloned().collect(),
            requires_equipment: Vec::new(),
            duration_s: process.duration_s.unwrap_or(1.0),
            energy_j: 0.0,
            waste: Vec::new(),
            verified: true,
        })
        .collect();
    let mut equipment_types: BTreeMap<String, EquipmentType> = BTreeMap::new();
    let mut equipment = Vec::new();
    for asset in model.assets.values().filter(|asset| asset.status == AssetStatus::Available) {
        let capabilities: BTreeSet<String> = asset.provides.iter().cloned().collect();
        equipment_types
            .entry(asset.kind.clone())
            .or_insert_with(|| EquipmentType {
                id: asset.kind.clone(),
                capabilities: BTreeSet::new(),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            })
            .capabilities
            .extend(capabilities);
        equipment.push(EquipmentInstance {
            id: asset.id.clone(),
            kind: asset.kind.clone(),
            health: 1.0,
            verified: true,
        });
    }
    let initial_inventory = model.lots.iter().filter(|lot| lot.quality == LotQuality::Accepted && lot.si > 0.0).fold(
        BTreeMap::new(),
        |mut inventory, lot| {
            *inventory.entry(lot.resource.clone()).or_insert(0.0) += lot.si;
            inventory
        },
    );
    Hypergraph { resources, equipment_types, equipment, recipes, initial_inventory }
}

pub fn available_equipment_kinds(model: &Model) -> BTreeSet<String> {
    model
        .assets
        .values()
        .filter(|asset| asset.status == AssetStatus::Available)
        .map(|asset| asset.kind.clone())
        .collect()
}
