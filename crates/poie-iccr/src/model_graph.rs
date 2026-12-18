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
        .map(|process| {
            // Preserve the constraints expressible in the planning hypergraph:
            // equipment creation outputs, kinds of occupied assets, and native
            // durability/verification state where the graph representation has
            // fields for it. Constraints the hypergraph cannot express
            // (specific asset identity, quality, wear dynamics, capacity) remain
            // a planner/executor gap and must be confirmed by the canonical run.
            let outputs_equipment: Vec<crate::model::AssetOutput> = model
                .asset_creations
                .get(&process.id)
                .map(|specs| {
                    specs
                        .iter()
                        .map(|spec| crate::model::AssetOutput {
                            kind: spec.kind.clone(),
                            count: spec.count,
                            verified_on_completion: spec.verified_on_completion,
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut requires_equipment: BTreeSet<String> = BTreeSet::new();
            for occupied in &process.occupies {
                if let Some(asset) = model.assets.get(occupied) {
                    requires_equipment.insert(asset.kind.clone());
                }
            }
            Recipe {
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
                outputs_equipment,
                requires_capabilities: process.requires_capabilities.iter().cloned().collect(),
                requires_equipment: requires_equipment.into_iter().collect(),
                duration_s: process.duration_s.unwrap_or(1.0),
                energy_j: 0.0,
                waste: Vec::new(),
                verified: true,
            }
        })
        .collect();
    let mut equipment_types: BTreeMap<String, EquipmentType> = BTreeMap::new();
    let mut equipment = Vec::new();
    let mut kind_min_health: BTreeMap<String, f64> = BTreeMap::new();
    for asset in model.assets.values() {
        let health = model.asset_health.get(&asset.id).map(|entry| entry.health).unwrap_or(1.0);
        let min_health = model.asset_health.get(&asset.id).map(|entry| entry.min_health).unwrap_or(0.0);
        let usable = asset.status == AssetStatus::Available && health + 1e-9 >= min_health;
        let _ = equipment_types.entry(asset.kind.clone()).or_insert_with(|| EquipmentType {
            id: asset.kind.clone(),
            capabilities: BTreeSet::new(),
            initial_health: 1.0,
            min_health: 0.0,
            wear_per_use: 0.0,
        });
        // Capabilities are per-provider-asset in the engine. Only healthy
        // Available assets may contribute their declared provides to the
        // kind-level projection; a degraded asset must not grant them.
        if usable {
            if let Some(entry) = equipment_types.get_mut(&asset.kind) {
                entry.capabilities.extend(asset.provides.iter().cloned());
            }
            kind_min_health
                .entry(asset.kind.clone())
                .and_modify(|current| *current = current.min(min_health))
                .or_insert(min_health);
            equipment.push(EquipmentInstance {
                id: asset.id.clone(),
                kind: asset.kind.clone(),
                health,
                verified: true,
            });
        }
    }
    for (kind, min_health) in kind_min_health {
        if let Some(entry) = equipment_types.get_mut(&kind) {
            entry.min_health = min_health;
        }
    }
    for specs in model.asset_creations.values() {
        for spec in specs {
            let entry = equipment_types.entry(spec.kind.clone()).or_insert_with(|| EquipmentType {
                id: spec.kind.clone(),
                capabilities: BTreeSet::new(),
                initial_health: 1.0,
                min_health: 0.0,
                wear_per_use: 0.0,
            });
            // Unverified creation does not provide capability until commissioning.
            if spec.verified_on_completion && spec.count > 0 {
                entry.capabilities.extend(spec.provides.iter().cloned());
            }
        }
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
        .filter(|asset| {
            if asset.status != AssetStatus::Available {
                return false;
            }
            let health = model.asset_health.get(&asset.id).map(|entry| entry.health).unwrap_or(1.0);
            let min_health = model.asset_health.get(&asset.id).map(|entry| entry.min_health).unwrap_or(0.0);
            health + 1e-9 >= min_health
        })
        .map(|asset| asset.kind.clone())
        .collect()
}
