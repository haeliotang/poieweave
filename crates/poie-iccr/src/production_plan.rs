// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 slice: recursive production planning from a resource target.
//!
//! The planner recursively expands recipe inputs and equipment capabilities,
//! detects unsupported cycles, and returns a post-order firing list. It is a
//! deterministic first-feasible planner, not an optimiser; `SearchLimit` is
//! never reported as infeasibility.

use crate::model::{Hypergraph, Recipe};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedStep {
    pub recipe: String,
    pub runs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    Unreachable(String),
    Unauthorized(String),
    Cycle(String),
    SearchLimit {
        steps: u64,
    },
    /// The first-feasible integer planner cannot represent a non-integer
    /// quantity exactly; fail closed instead of rounding into a different plan.
    UnsupportedAmount(String),
}

/// Human-preset planning authorization boundary.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanningAuthorization {
    pub allowed_capabilities: BTreeSet<String>,
    pub allowed_equipment_kinds: BTreeSet<String>,
}

type PlannerSnapshot =
    (BTreeMap<String, u64>, BTreeMap<String, u64>, BTreeSet<String>, BTreeSet<String>, Vec<PlannedStep>);

struct Planner<'a> {
    graph: &'a Hypergraph,
    inventory: BTreeMap<String, u64>,
    remaining: BTreeMap<String, u64>,
    producers: BTreeMap<String, Vec<usize>>,
    equipment_producers: BTreeMap<String, Vec<usize>>,
    capabilities: BTreeSet<String>,
    equipment: BTreeSet<String>,
    visiting: BTreeSet<String>,
    steps: Vec<PlannedStep>,
    limit: u64,
    authorization: Option<&'a PlanningAuthorization>,
}

impl<'a> Planner<'a> {
    fn new(
        graph: &'a Hypergraph,
        limit: u64,
        inventory_override: Option<&BTreeMap<String, f64>>,
        equipment_override: Option<&BTreeSet<String>>,
        authorization: Option<&'a PlanningAuthorization>,
    ) -> Self {
        let mut producers: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut equipment_producers: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, recipe) in graph.recipes.iter().enumerate() {
            for output in &recipe.outputs {
                producers.entry(output.resource.clone()).or_default().push(index);
            }
            for output in &recipe.outputs_equipment {
                equipment_producers.entry(output.kind.clone()).or_default().push(index);
            }
        }
        let mut inventory = BTreeMap::new();
        let inventory_source = inventory_override.unwrap_or(&graph.initial_inventory);
        for (resource, amount) in inventory_source {
            if *amount >= 0.0 && (*amount - amount.round()).abs() < 1e-9 {
                inventory.insert(resource.clone(), amount.round() as u64);
            }
        }
        let mut equipment: BTreeSet<String> = match equipment_override {
            Some(override_equipment) => override_equipment.clone(),
            None => graph
                .equipment
                .iter()
                .filter(|item| graph.equipment_available(&item.kind))
                .map(|item| item.kind.clone())
                .collect(),
        };
        if let Some(authorization) = authorization {
            // Initial equipment outside the human-preset allowlist must not
            // smuggle its capabilities past the authorization boundary.
            equipment.retain(|kind| authorization.allowed_equipment_kinds.contains(kind));
        }
        let mut capabilities = BTreeSet::new();
        for kind in &equipment {
            if let Some(definition) = graph.equipment_types.get(kind) {
                capabilities.extend(definition.capabilities.iter().cloned());
            }
        }
        Self {
            graph,
            inventory,
            remaining: BTreeMap::new(),
            producers,
            equipment_producers,
            capabilities,
            equipment,
            visiting: BTreeSet::new(),
            steps: Vec::new(),
            limit,
            authorization,
        }
    }

    fn push_step(&mut self, recipe: &Recipe, runs: u64) -> bool {
        let planned_runs: u64 = self.steps.iter().map(|step| step.runs).sum();
        // The budget is expressed in firing runs, not distinct step rows: a
        // single recipe with `runs=3` still consumes three firings of budget.
        if planned_runs + runs > self.limit {
            return false;
        }
        if let Some(step) = self.steps.iter_mut().find(|step| step.recipe == recipe.id) {
            step.runs += runs;
        } else {
            self.steps.push(PlannedStep { recipe: recipe.id.clone(), runs });
        }
        for output in recipe.outputs.iter().chain(recipe.waste.iter()) {
            *self.remaining.entry(output.resource.clone()).or_insert(0) += (output.amount * runs as f64).round() as u64;
        }
        for output in &recipe.outputs_equipment {
            // Unverified creation produces an Unknown asset which provides no
            // capability until a commissioning step. This planner models no
            // commissioning, so only verified creation contributes equipment.
            if output.verified_on_completion && output.count > 0 {
                self.equipment.insert(output.kind.clone());
                if let Some(kind) = self.graph.equipment_types.get(&output.kind) {
                    self.capabilities.extend(kind.capabilities.iter().cloned());
                }
            }
        }
        true
    }

    fn snapshot(&self) -> PlannerSnapshot {
        (
            self.inventory.clone(),
            self.remaining.clone(),
            self.equipment.clone(),
            self.capabilities.clone(),
            self.steps.clone(),
        )
    }

    fn restore(&mut self, snap: PlannerSnapshot) {
        self.inventory = snap.0;
        self.remaining = snap.1;
        self.equipment = snap.2;
        self.capabilities = snap.3;
        self.steps = snap.4;
    }

    fn recipe_grants_equipment(recipe: &Recipe, kind: &str) -> bool {
        recipe
            .outputs_equipment
            .iter()
            .any(|output| output.kind == kind && output.verified_on_completion && output.count > 0)
    }

    fn ensure_equipment(&mut self, kind: &str) -> Result<(), PlanError> {
        if let Some(authorization) = self.authorization {
            if !authorization.allowed_equipment_kinds.contains(kind) {
                return Err(PlanError::Unauthorized(format!("equipment:{kind}")));
            }
        }
        if self.equipment.contains(kind) {
            return Ok(());
        }
        if !self.visiting.insert(format!("equipment:{kind}")) {
            return Err(PlanError::Cycle(kind.to_string()));
        }
        let candidates = self.equipment_producers.get(kind).cloned().unwrap_or_default();
        for index in candidates {
            let recipe = self.graph.recipes[index].clone();
            if !Self::recipe_grants_equipment(&recipe, kind) {
                continue;
            }
            let snap = self.snapshot();
            match self.ensure_recipe(&recipe) {
                Ok(true) => {
                    self.equipment.insert(kind.to_string());
                    if let Some(definition) = self.graph.equipment_types.get(kind) {
                        self.capabilities.extend(definition.capabilities.iter().cloned());
                    }
                    self.visiting.remove(&format!("equipment:{kind}"));
                    return Ok(());
                }
                Ok(false) => {
                    self.restore(snap);
                    continue;
                }
                Err(PlanError::SearchLimit { steps }) => {
                    self.visiting.remove(&format!("equipment:{kind}"));
                    return Err(PlanError::SearchLimit { steps });
                }
                Err(PlanError::Unauthorized(value)) => {
                    self.visiting.remove(&format!("equipment:{kind}"));
                    return Err(PlanError::Unauthorized(value));
                }
                Err(_) => {
                    self.restore(snap);
                    continue;
                }
            }
        }
        self.visiting.remove(&format!("equipment:{kind}"));
        Err(PlanError::Unreachable(format!("equipment:{kind}")))
    }

    fn ensure_capability(&mut self, capability: &str) -> Result<(), PlanError> {
        if let Some(authorization) = self.authorization {
            if !authorization.allowed_capabilities.contains(capability) {
                return Err(PlanError::Unauthorized(format!("capability:{capability}")));
            }
        }
        if self.capabilities.contains(capability) {
            return Ok(());
        }
        let kinds: Vec<String> = self
            .graph
            .equipment_types
            .values()
            .filter(|kind| kind.capabilities.contains(capability))
            .map(|kind| kind.id.clone())
            .collect();
        for kind in kinds {
            let snap = self.snapshot();
            match self.ensure_equipment(&kind) {
                Ok(()) => {
                    if self.capabilities.contains(capability) {
                        return Ok(());
                    }
                    self.restore(snap);
                }
                Err(PlanError::Unauthorized(value)) => return Err(PlanError::Unauthorized(value)),
                Err(PlanError::SearchLimit { steps }) => return Err(PlanError::SearchLimit { steps }),
                Err(_) => self.restore(snap),
            }
        }
        Err(PlanError::Unreachable(format!("capability:{capability}")))
    }

    /// Returns true when the recipe can be made feasible and was planned.
    fn ensure_recipe(&mut self, recipe: &Recipe) -> Result<bool, PlanError> {
        let id = recipe.id.clone();
        if !self.visiting.insert(id.clone()) {
            return Err(PlanError::Cycle(id));
        }
        for capability in &recipe.requires_capabilities {
            match self.ensure_capability(capability) {
                Ok(()) => {}
                Err(PlanError::Unauthorized(value)) => {
                    self.visiting.remove(&id);
                    return Err(PlanError::Unauthorized(value));
                }
                Err(_) => {
                    self.visiting.remove(&id);
                    return Ok(false);
                }
            }
        }
        for kind in &recipe.requires_equipment {
            match self.ensure_equipment(kind) {
                Ok(()) => {}
                Err(PlanError::Unauthorized(value)) => {
                    self.visiting.remove(&id);
                    return Err(PlanError::Unauthorized(value));
                }
                Err(_) => {
                    self.visiting.remove(&id);
                    return Ok(false);
                }
            }
        }
        if let Some(authorization) = self.authorization {
            for output in &recipe.outputs_equipment {
                if output.count == 0 || !output.verified_on_completion {
                    continue;
                }
                if !authorization.allowed_equipment_kinds.contains(&output.kind) {
                    self.visiting.remove(&id);
                    return Err(PlanError::Unauthorized(format!("equipment:{}", output.kind)));
                }
                if let Some(definition) = self.graph.equipment_types.get(&output.kind) {
                    for capability in &definition.capabilities {
                        if !authorization.allowed_capabilities.contains(capability) {
                            self.visiting.remove(&id);
                            return Err(PlanError::Unauthorized(format!("capability:{capability}")));
                        }
                    }
                }
            }
        }
        let mut runs = 1u64;
        // Equipment creation needs one or more runs; resource targets drive the
        // caller's ensure_resource. Inputs are satisfied recursively below.
        for input in &recipe.inputs {
            if input.amount <= 0.0 {
                continue;
            }
            let need = input.amount.ceil() as u64 * runs;
            if let Err(error) = self.ensure_resource(&input.resource, need) {
                self.visiting.remove(&id);
                return match error {
                    PlanError::Unreachable(_) => Ok(false),
                    other => Err(other),
                };
            }
        }
        runs = runs.max(1);
        if !self.push_step(recipe, runs) {
            self.visiting.remove(&id);
            return Err(PlanError::SearchLimit { steps: self.limit });
        }
        self.visiting.remove(&id);
        Ok(true)
    }

    fn ensure_resource(&mut self, resource: &str, need: u64) -> Result<(), PlanError> {
        let available = self.inventory.get(resource).copied().unwrap_or(0);
        if available >= need {
            self.inventory.insert(resource.to_string(), available - need);
            return Ok(());
        }
        let mut shortfall = need - available;
        self.inventory.insert(resource.to_string(), 0);
        let produced = self.remaining.get(resource).copied().unwrap_or(0);
        if produced > 0 {
            let used = produced.min(shortfall);
            shortfall -= used;
            self.remaining.insert(resource.to_string(), produced - used);
        }
        if shortfall == 0 {
            return Ok(());
        }
        let producers = self.producers.get(resource).cloned().unwrap_or_default();
        for index in producers {
            let recipe = self.graph.recipes[index].clone();
            let output_amount: u64 = recipe
                .outputs
                .iter()
                .filter(|output| output.resource == resource)
                .map(|output| output.amount.ceil() as u64)
                .max()
                .unwrap_or(1);
            let runs = shortfall.div_ceil(output_amount.max(1));
            let snap = self.snapshot();
            match self.ensure_recipe(&recipe) {
                Ok(true) => {
                    // ensure_recipe planned one run; add additional runs when
                    // the target needs more than the recipe produces.
                    for _ in 1..runs {
                        match self.ensure_recipe(&recipe) {
                            Ok(true) => {}
                            Ok(false) => break,
                            Err(error) => {
                                self.restore(snap);
                                return Err(error);
                            }
                        }
                    }
                    let produced = self.remaining.get(resource).copied().unwrap_or(0);
                    let used = produced.min(shortfall);
                    self.remaining.insert(resource.to_string(), produced - used);
                    shortfall -= used;
                    if shortfall == 0 {
                        return Ok(());
                    }
                }
                Ok(false) => {
                    // A failed producer attempt must not leak consumed inputs or
                    // partially pushed steps into the next candidate.
                    self.restore(snap);
                    continue;
                }
                Err(error) => {
                    self.restore(snap);
                    return Err(error);
                }
            }
        }
        Err(PlanError::Unreachable(resource.to_string()))
    }
}

fn validate_integer_amounts(graph: &Hypergraph) -> Result<(), PlanError> {
    let integral = |amount: f64| amount.is_finite() && (amount - amount.round()).abs() < 1e-9;
    for (resource, amount) in &graph.initial_inventory {
        if !integral(*amount) {
            return Err(PlanError::UnsupportedAmount(format!("initial_inventory.{resource}={amount}")));
        }
    }
    for recipe in &graph.recipes {
        for flow in recipe.inputs.iter().chain(recipe.outputs.iter()).chain(recipe.waste.iter()) {
            if !integral(flow.amount) {
                return Err(PlanError::UnsupportedAmount(format!("{}:{}={}", recipe.id, flow.resource, flow.amount)));
            }
        }
    }
    Ok(())
}

pub fn plan_production(
    graph: &Hypergraph,
    target: &BTreeMap<String, u64>,
    max_steps: u64,
) -> Result<Vec<PlannedStep>, PlanError> {
    plan_production_from(graph, target, max_steps, None, None)
}

/// Replans from an explicit current state (remaining inventory and available
/// equipment kinds) after a disruption.
pub fn plan_production_from(
    graph: &Hypergraph,
    target: &BTreeMap<String, u64>,
    max_steps: u64,
    inventory: Option<&BTreeMap<String, f64>>,
    equipment: Option<&BTreeSet<String>>,
) -> Result<Vec<PlannedStep>, PlanError> {
    validate_integer_amounts(graph)?;
    if let Some(override_inventory) = inventory {
        for (resource, amount) in override_inventory {
            if !amount.is_finite() || (amount - amount.round()).abs() >= 1e-9 {
                return Err(PlanError::UnsupportedAmount(format!("inventory_override.{resource}={amount}")));
            }
        }
    }
    let mut planner = Planner::new(graph, max_steps, inventory, equipment, None);
    for (resource, need) in target {
        planner.ensure_resource(resource, *need)?;
    }
    Ok(planner.steps)
}

/// Plans only inside a human-preset authorization boundary. Recipes needing a
/// capability or equipment kind outside the boundary are rejected explicitly.
pub fn plan_production_authorized(
    graph: &Hypergraph,
    target: &BTreeMap<String, u64>,
    max_steps: u64,
    authorization: &PlanningAuthorization,
) -> Result<Vec<PlannedStep>, PlanError> {
    validate_integer_amounts(graph)?;
    let mut planner = Planner::new(graph, max_steps, None, None, Some(authorization));
    for (resource, need) in target {
        planner.ensure_resource(resource, *need)?;
    }
    Ok(planner.steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn recipe(id: &str, inputs: &[(&str, f64)], outputs: &[(&str, f64)]) -> Recipe {
        Recipe {
            id: id.into(),
            inputs: inputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs: outputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        }
    }

    #[test]
    fn plans_multilevel_chain_in_postorder() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![
                recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]),
                recipe("machine", &[("steel", 1.0)], &[("part", 1.0)]),
            ],
            initial_inventory: BTreeMap::from([("ore".into(), 2.0)]),
        };
        let steps = plan_production(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8).unwrap();
        let ids: Vec<&str> = steps.iter().map(|step| step.recipe.as_str()).collect();
        assert_eq!(ids, vec!["smelt", "machine"]);
    }

    #[test]
    fn plans_bootstrap_equipment_recursively() {
        let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
        make_press.outputs_equipment =
            vec![crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        let mut stamp = recipe("stamp", &[("steel", 1.0)], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![],
            recipes: vec![recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]), make_press, stamp],
            initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
        };
        let steps = plan_production(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8).unwrap();
        assert!(steps.iter().any(|step| step.recipe == "make-press"));
        assert!(steps.iter().any(|step| step.recipe == "stamp"));
    }

    #[test]
    fn unsupported_cycle_is_unreachable() {
        let mut make = recipe("a-from-b", &[("b", 1.0)], &[("a", 1.0)]);
        make.requires_capabilities = BTreeSet::from(["magic".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["a".into(), "b".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![make, recipe("b-from-a", &[("a", 1.0)], &[("b", 1.0)])],
            initial_inventory: BTreeMap::new(),
        };
        assert!(matches!(
            plan_production(&graph, &BTreeMap::from([("a".to_string(), 1)]), 8),
            Err(PlanError::Unreachable(_))
        ));
    }

    #[test]
    fn step_limit_is_not_infeasibility() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["r0".into(), "r1".into(), "r2".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![recipe("s0", &[("r0", 1.0)], &[("r1", 1.0)]), recipe("s1", &[("r1", 1.0)], &[("r2", 1.0)])],
            initial_inventory: BTreeMap::from([("r0".into(), 1.0)]),
        };
        assert!(matches!(
            plan_production(&graph, &BTreeMap::from([("r2".to_string(), 1)]), 1),
            Err(PlanError::SearchLimit { .. })
        ));
    }
    #[test]
    fn unverified_equipment_does_not_grant_capability() {
        let mut make = recipe("make-unverified", &[("steel", 1.0)], &[]);
        make.outputs_equipment =
            vec![crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: false }];
        let mut stamp = recipe("stamp", &[("steel", 1.0)], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![],
            recipes: vec![make, stamp],
            initial_inventory: BTreeMap::from([("steel".into(), 2.0)]),
        };
        assert!(matches!(
            plan_production(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8),
            Err(PlanError::Unreachable(_))
        ));
    }

    #[test]
    fn failed_producer_attempt_is_rolled_back() {
        let p1 = recipe("p1", &[("a", 1.0), ("b", 1.0)], &[("x", 1.0)]);
        let p2 = recipe("p2", &[("a", 1.0)], &[("x", 1.0)]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["a".into(), "b".into(), "x".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![p1, p2],
            initial_inventory: BTreeMap::from([("a".into(), 1.0)]),
        };
        let steps = plan_production(&graph, &BTreeMap::from([("x".to_string(), 1)]), 8);
        match steps {
            Ok(steps) => assert_eq!(steps, vec![PlannedStep { recipe: "p2".into(), runs: 1 }]),
            Err(error) => panic!("feasible producer p2 was masked by failed p1: {error:?}"),
        }
    }

    #[test]
    fn run_budget_counts_repeated_runs() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![
                recipe("grind", &[("ore", 1.0)], &[("steel", 1.0)]),
                recipe("assemble", &[("steel", 3.0)], &[("part", 1.0)]),
            ],
            initial_inventory: BTreeMap::from([("ore".into(), 3.0)]),
        };
        assert!(matches!(
            plan_production(&graph, &BTreeMap::from([("part".to_string(), 1)]), 2),
            Err(PlanError::SearchLimit { .. })
        ));
    }

    #[test]
    fn authorization_blocks_initial_equipment_capability_bypass() {
        let mut stamp = recipe("stamp", &[], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![crate::model::EquipmentInstance {
                id: "press-1".into(),
                kind: "press".into(),
                health: 1.0,
                verified: true,
            }],
            recipes: vec![stamp],
            initial_inventory: BTreeMap::new(),
        };
        let authorization = PlanningAuthorization {
            allowed_capabilities: BTreeSet::from(["stamp".into()]),
            allowed_equipment_kinds: BTreeSet::new(),
        };
        assert!(matches!(
            plan_production_authorized(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8, &authorization),
            Err(PlanError::Unauthorized(_))
        ));
        assert!(plan_production(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8).is_ok());
    }

    #[test]
    fn unauthorized_equipment_producer_is_reported_as_unauthorized() {
        let mut make = recipe("make-press", &[("steel", 1.0)], &[]);
        make.outputs_equipment =
            vec![crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        let mut stamp = recipe("stamp", &[("steel", 1.0)], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![],
            recipes: vec![make, stamp],
            initial_inventory: BTreeMap::from([("steel".into(), 2.0)]),
        };
        let authorization = PlanningAuthorization {
            allowed_capabilities: BTreeSet::from(["stamp".into()]),
            allowed_equipment_kinds: BTreeSet::new(),
        };
        assert!(matches!(
            plan_production_authorized(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8, &authorization),
            Err(PlanError::Unauthorized(_))
        ));
    }

    #[test]
    fn non_integer_amount_fails_closed_instead_of_rounding() {
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![recipe("smelt", &[("ore", 1.0)], &[("steel", 0.6)])],
            initial_inventory: BTreeMap::from([("ore".into(), 1.0)]),
        };
        assert!(matches!(
            plan_production(&graph, &BTreeMap::from([("steel".to_string(), 1)]), 8),
            Err(PlanError::UnsupportedAmount(_))
        ));
    }

    #[test]
    fn non_integer_waste_fails_closed() {
        let mut first = recipe("a", &[("ore", 1.0)], &[("y", 1.0)]);
        first.waste = vec![Quantity { resource: "x".into(), amount: 0.6 }];
        let second = recipe("b", &[("y", 1.0), ("x", 1.0)], &[("part", 1.0)]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["ore".into(), "x".into(), "y".into(), "part".into()]),
            equipment_types: BTreeMap::new(),
            equipment: vec![],
            recipes: vec![first, second],
            initial_inventory: BTreeMap::from([("ore".into(), 1.0)]),
        };
        assert!(matches!(
            plan_production(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8),
            Err(PlanError::UnsupportedAmount(_))
        ));
    }

    #[test]
    fn authorized_recipe_cannot_create_disallowed_equipment_kind() {
        let mut make = recipe("make-multi", &[], &[]);
        make.outputs_equipment = vec![
            crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true },
            crate::model::AssetOutput { kind: "robot".into(), count: 1, verified_on_completion: true },
        ];
        let mut stamp = recipe("stamp", &[], &[("part", 1.0)]);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["part".into()]),
            equipment_types: BTreeMap::from([
                (
                    "press".to_string(),
                    EquipmentType {
                        id: "press".into(),
                        capabilities: BTreeSet::from(["stamp".into()]),
                        initial_health: 1.0,
                        min_health: 0.2,
                        wear_per_use: 0.0,
                    },
                ),
                (
                    "robot".to_string(),
                    EquipmentType {
                        id: "robot".into(),
                        capabilities: BTreeSet::from(["lift".into()]),
                        initial_health: 1.0,
                        min_health: 0.2,
                        wear_per_use: 0.0,
                    },
                ),
            ]),
            equipment: vec![],
            recipes: vec![make, stamp],
            initial_inventory: BTreeMap::new(),
        };
        let authorization = PlanningAuthorization {
            allowed_capabilities: BTreeSet::from(["stamp".into()]),
            allowed_equipment_kinds: BTreeSet::from(["press".into()]),
        };
        assert!(matches!(
            plan_production_authorized(&graph, &BTreeMap::from([("part".to_string(), 1)]), 8, &authorization),
            Err(PlanError::Unauthorized(value)) if value.contains("robot")
        ));
    }
}

#[cfg(test)]
mod replan_tests {
    use super::*;
    use crate::model::{EquipmentInstance, EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn recipe(id: &str, inputs: &[(&str, f64)], outputs: &[(&str, f64)]) -> Recipe {
        Recipe {
            id: id.into(),
            inputs: inputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs: outputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        }
    }

    fn graph(press_available: bool) -> Hypergraph {
        let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
        make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
        make_press.outputs_equipment =
            vec![crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        let mut manual = recipe("make-press-manual", &[("steel", 2.0)], &[]);
        manual.outputs_equipment =
            vec![crate::model::AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        let mut stamp_part = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
        stamp_part.requires_capabilities = BTreeSet::from(["stamp".into()]);
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: if press_available {
                vec![EquipmentInstance { id: "press-1".into(), kind: "press".into(), health: 1.0, verified: true }]
            } else {
                vec![]
            },
            recipes: vec![recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]), make_press, manual, stamp_part],
            initial_inventory: BTreeMap::from([("ore".into(), 8.0)]),
        }
    }

    #[test]
    fn after_capability_loss_planner_chooses_alternative_route() {
        let target = BTreeMap::from([("part".to_string(), 1u64)]);
        let normal = plan_production(&graph(true), &target, 16).unwrap();
        assert!(!normal.iter().any(|step| step.recipe == "make-press-manual"));

        let inventory = BTreeMap::from([("ore".to_string(), 8.0)]);
        let no_equipment = BTreeSet::new();
        let replanned =
            plan_production_from(&graph(false), &target, 16, Some(&inventory), Some(&no_equipment)).unwrap();
        assert!(replanned.iter().any(|step| step.recipe == "make-press-manual"), "replanned: {replanned:?}");
        assert!(!replanned.iter().any(|step| step.recipe == "make-press"));
    }
}

#[cfg(test)]
mod authorization_tests {
    use super::*;
    use crate::model::{EquipmentInstance, EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn graph() -> Hypergraph {
        let smelt = Recipe {
            id: "smelt".into(),
            inputs: vec![Quantity { resource: "ore".into(), amount: 1.0 }],
            outputs: vec![Quantity { resource: "steel".into(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        };
        let stamp = Recipe {
            id: "stamp".into(),
            inputs: vec![Quantity { resource: "steel".into(), amount: 1.0 }],
            outputs: vec![Quantity { resource: "part".into(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::from(["stamp".into()]),
            requires_equipment: vec!["press".into()],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        };
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![EquipmentInstance {
                id: "bootstrap".into(),
                kind: "press".into(),
                health: 1.0,
                verified: true,
            }],
            recipes: vec![smelt, stamp],
            initial_inventory: BTreeMap::from([("ore".into(), 1.0)]),
        }
    }

    fn target() -> BTreeMap<String, u64> {
        BTreeMap::from([("part".to_string(), 1)])
    }

    #[test]
    fn authorized_plan_within_boundary_succeeds() {
        let authorization = PlanningAuthorization {
            allowed_capabilities: BTreeSet::from(["stamp".into()]),
            allowed_equipment_kinds: BTreeSet::from(["press".into()]),
        };
        let steps = plan_production_authorized(&graph(), &target(), 16, &authorization).expect("plan");
        assert!(steps.iter().any(|step| step.recipe == "stamp"));
    }

    #[test]
    fn missing_capability_authorization_is_explicit() {
        let authorization = PlanningAuthorization::default();
        assert!(matches!(
            plan_production_authorized(&graph(), &target(), 16, &authorization),
            Err(PlanError::Unauthorized(_))
        ));
    }

    #[test]
    fn missing_equipment_kind_authorization_is_explicit() {
        let authorization = PlanningAuthorization {
            allowed_capabilities: BTreeSet::from(["stamp".into()]),
            allowed_equipment_kinds: BTreeSet::new(),
        };
        assert!(matches!(
            plan_production_authorized(&graph(), &target(), 16, &authorization),
            Err(PlanError::Unauthorized(_))
        ));
    }
}
