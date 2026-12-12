// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: external-dependency changes and future reproduction potential
//! of an expansion, computed from the ICCR production graph.

use crate::model::Hypergraph;
use crate::production_plan::PlannedStep;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalDependencyReport {
    pub baseline: BTreeSet<String>,
    pub expanded: BTreeSet<String>,
    pub removed: BTreeSet<String>,
    pub added: BTreeSet<String>,
}

/// Resources consumed by planned steps that no planned step produces and that
/// are not in the initial inventory are external dependencies.
pub fn planned_external_dependencies(graph: &Hypergraph, steps: &[PlannedStep]) -> BTreeSet<String> {
    let planned: BTreeSet<&str> = steps.iter().map(|step| step.recipe.as_str()).collect();
    let mut produced: BTreeSet<String> = graph.initial_inventory.keys().cloned().collect();
    let mut consumed: BTreeSet<String> = BTreeSet::new();
    for recipe in &graph.recipes {
        if !planned.contains(recipe.id.as_str()) {
            continue;
        }
        for output in &recipe.outputs {
            produced.insert(output.resource.clone());
        }
        for input in &recipe.inputs {
            consumed.insert(input.resource.clone());
        }
    }
    consumed.difference(&produced).cloned().collect()
}

pub fn compare_external_dependencies(
    graph: &Hypergraph,
    baseline: &[PlannedStep],
    expanded: &[PlannedStep],
) -> ExternalDependencyReport {
    let baseline = planned_external_dependencies(graph, baseline);
    let expanded = planned_external_dependencies(graph, expanded);
    ExternalDependencyReport {
        removed: baseline.difference(&expanded).cloned().collect(),
        added: expanded.difference(&baseline).cloned().collect(),
        baseline,
        expanded,
    }
}

/// Equipment kinds that can be produced by a recipe whose required capabilities
/// are provided by the produced kind itself (or by already-available equipment).
pub fn self_reproduction_potential(graph: &Hypergraph) -> BTreeSet<String> {
    let mut available: BTreeSet<String> = graph
        .equipment
        .iter()
        .filter(|instance| instance.verified)
        .flat_map(|instance| {
            graph.equipment_types.get(&instance.kind).map(|kind| kind.capabilities.iter().cloned()).unwrap_or_default()
        })
        .collect();
    let mut reproducible = BTreeSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for recipe in &graph.recipes {
            if !recipe.requires_capabilities.iter().all(|capability| available.contains(capability)) {
                continue;
            }
            for output in &recipe.outputs_equipment {
                if let Some(kind) = graph.equipment_types.get(&output.kind) {
                    if reproducible.insert(output.kind.clone()) {
                        available.extend(kind.capabilities.iter().cloned());
                        changed = true;
                    }
                }
            }
        }
    }
    reproducible
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AssetOutput, EquipmentInstance, EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn recipe(id: &str, inputs: &[(&str, f64)], outputs: &[(&str, f64)], capabilities: &[&str]) -> Recipe {
        Recipe {
            id: id.into(),
            inputs: inputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs: outputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs_equipment: vec![],
            requires_capabilities: capabilities.iter().map(|capability| capability.to_string()).collect(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        }
    }

    fn graph() -> Hypergraph {
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into(), "catalyst".into()]),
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
            recipes: vec![
                recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)], &[]),
                recipe("stamp", &[("steel", 1.0), ("catalyst", 0.1)], &[("part", 1.0)], &["stamp"]),
                recipe("make-catalyst", &[("ore", 2.0)], &[("catalyst", 1.0)], &[]),
            ],
            initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
        }
    }

    fn steps(ids: &[&str]) -> Vec<PlannedStep> {
        ids.iter().map(|id| PlannedStep { recipe: id.to_string(), runs: 1 }).collect()
    }

    #[test]
    fn expansion_removes_external_catalyst_dependency() {
        let baseline = steps(&["smelt", "stamp"]);
        let expanded = steps(&["smelt", "make-catalyst", "stamp"]);
        let report = compare_external_dependencies(&graph(), &baseline, &expanded);
        assert!(report.removed.contains("catalyst"), "{report:?}");
        assert!(report.added.is_empty());
    }

    #[test]
    fn self_reproduction_potential_is_detected() {
        let mut graph = graph();
        let mut make_press = recipe("make-press", &[("steel", 2.0)], &[], &["stamp"]);
        make_press.outputs_equipment =
            vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
        graph.recipes.push(make_press);
        let potential = self_reproduction_potential(&graph);
        assert!(potential.contains("press"), "{potential:?}");
    }

    #[test]
    fn expansion_can_add_future_reproduction_potential() {
        let baseline = graph();
        assert!(!self_reproduction_potential(&baseline).contains("press2"));
        let mut expanded = baseline;
        expanded.equipment_types.insert(
            "press2".into(),
            EquipmentType {
                id: "press2".into(),
                capabilities: BTreeSet::from(["stamp2".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        );
        expanded.equipment.push(EquipmentInstance {
            id: "press2-1".into(),
            kind: "press2".into(),
            health: 1.0,
            verified: true,
        });
        let mut make_press2 = recipe("make-press2", &[("steel", 2.0)], &[], &["stamp2"]);
        make_press2.outputs_equipment =
            vec![AssetOutput { kind: "press2".into(), count: 1, verified_on_completion: true }];
        expanded.recipes.push(make_press2);
        assert!(self_reproduction_potential(&expanded).contains("press2"));
    }
}
