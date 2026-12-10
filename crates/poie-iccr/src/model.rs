// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Typed production hypergraph model (Gate 1).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub resource: String,
    pub amount: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssetOutput {
    pub kind: String,
    pub count: u32,
    /// Newly manufactured equipment must complete commissioning/verification
    /// before it counts as a verified capability.
    pub verified_on_completion: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub id: String,
    pub inputs: Vec<Quantity>,
    pub outputs: Vec<Quantity>,
    #[serde(default)]
    pub outputs_equipment: Vec<AssetOutput>,
    #[serde(default)]
    pub requires_capabilities: BTreeSet<String>,
    #[serde(default)]
    pub requires_equipment: Vec<String>,
    pub duration_s: f64,
    #[serde(default)]
    pub energy_j: f64,
    #[serde(default)]
    pub waste: Vec<Quantity>,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquipmentType {
    pub id: String,
    pub capabilities: BTreeSet<String>,
    #[serde(default)]
    pub initial_health: f64,
    #[serde(default)]
    pub min_health: f64,
    #[serde(default)]
    pub wear_per_use: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquipmentInstance {
    pub id: String,
    pub kind: String,
    #[serde(default = "one")]
    pub health: f64,
    #[serde(default)]
    pub verified: bool,
}

fn one() -> f64 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hypergraph {
    pub resources: BTreeSet<String>,
    pub equipment_types: BTreeMap<String, EquipmentType>,
    pub equipment: Vec<EquipmentInstance>,
    pub recipes: Vec<Recipe>,
    pub initial_inventory: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValidationError {
    DuplicateRecipe(String),
    DuplicateEquipmentType(String),
    UnknownEquipmentType(String),
    NegativeQuantity(String),
    EmptyOutputs(String),
    InvalidHealth(String),
    UnknownResource(String),
}

impl Hypergraph {
    pub fn validate(&self) -> Result<(), ValidationError> {
        let mut recipe_ids = BTreeSet::new();
        for recipe in &self.recipes {
            if !recipe_ids.insert(recipe.id.clone()) {
                return Err(ValidationError::DuplicateRecipe(recipe.id.clone()));
            }
            if recipe.outputs.is_empty() && recipe.outputs_equipment.is_empty() {
                return Err(ValidationError::EmptyOutputs(recipe.id.clone()));
            }
            for quantity in recipe.inputs.iter().chain(recipe.outputs.iter()).chain(recipe.waste.iter()) {
                if quantity.amount < 0.0 {
                    return Err(ValidationError::NegativeQuantity(quantity.resource.clone()));
                }
                if !self.resources.contains(&quantity.resource)
                    && !self.initial_inventory.contains_key(&quantity.resource)
                {
                    return Err(ValidationError::UnknownResource(quantity.resource.clone()));
                }
            }
            for kind in &recipe.requires_equipment {
                if !self.equipment_types.contains_key(kind) {
                    return Err(ValidationError::UnknownEquipmentType(kind.clone()));
                }
            }
            for output in &recipe.outputs_equipment {
                if !self.equipment_types.contains_key(&output.kind) {
                    return Err(ValidationError::UnknownEquipmentType(output.kind.clone()));
                }
            }
        }
        let mut equipment_ids = BTreeSet::new();
        for equipment in &self.equipment {
            if !equipment_ids.insert(equipment.id.clone()) {
                return Err(ValidationError::DuplicateEquipmentType(equipment.id.clone()));
            }
            if !self.equipment_types.contains_key(&equipment.kind) {
                return Err(ValidationError::UnknownEquipmentType(equipment.kind.clone()));
            }
            if !(0.0..=1.0).contains(&equipment.health) {
                return Err(ValidationError::InvalidHealth(equipment.id.clone()));
            }
        }
        let mut type_ids = BTreeSet::new();
        for (id, kind) in &self.equipment_types {
            if !type_ids.insert(id.clone()) {
                return Err(ValidationError::DuplicateEquipmentType(id.clone()));
            }
            if !(0.0..=1.0).contains(&kind.min_health) {
                return Err(ValidationError::InvalidHealth(id.clone()));
            }
        }
        for (resource, amount) in &self.initial_inventory {
            if *amount < 0.0 {
                return Err(ValidationError::NegativeQuantity(resource.clone()));
            }
        }
        Ok(())
    }

    pub fn capability_set(&self) -> BTreeSet<String> {
        let mut capabilities = BTreeSet::new();
        for equipment in &self.equipment {
            let Some(kind) = self.equipment_types.get(&equipment.kind) else { continue };
            if equipment.verified && equipment.health + 1e-9 >= kind.min_health {
                capabilities.extend(kind.capabilities.iter().cloned());
            }
        }
        capabilities
    }

    pub fn equipment_available(&self, kind: &str) -> bool {
        self.equipment.iter().any(|equipment| {
            equipment.kind == kind
                && equipment.verified
                && self
                    .equipment_types
                    .get(&equipment.kind)
                    .is_some_and(|definition| equipment.health + 1e-9 >= definition.min_health)
        })
    }
}
