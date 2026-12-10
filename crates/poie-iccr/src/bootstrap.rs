// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 slice: exact minimal bootstrap search over user-supplied candidate
//! bundles. The search is exhaustive for small candidate sets and returns all
//! inclusion-minimal solutions (a Pareto set under subset inclusion), never a
//! single arbitrary optimum. Exhausting the search budget is reported as
//! `SearchLimit`, not as infeasibility.

use crate::closure::{closure, ClosureReport};
use crate::model::{EquipmentInstance, Hypergraph};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BootstrapItem {
    Equipment { kind: String },
    Resource { resource: String, amount: f64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BootstrapCandidate {
    pub id: String,
    pub items: Vec<BootstrapItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BootstrapSolution {
    pub candidate_indices: Vec<usize>,
    pub candidate_ids: Vec<String>,
    pub closure: ClosureReport,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SearchReport {
    pub solutions: Vec<BootstrapSolution>,
    pub subsets_examined: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BootstrapError {
    /// The exhaustive budget was exhausted; this is not a proof of infeasibility.
    SearchLimit {
        limit: u64,
    },
    InvalidCandidate(String),
}

fn apply_bundle(
    graph: &Hypergraph,
    candidates: &[BootstrapCandidate],
    subset: &[usize],
) -> Result<Hypergraph, BootstrapError> {
    let mut injected = graph.clone();
    for &index in subset {
        for item in &candidates[index].items {
            match item {
                BootstrapItem::Resource { resource, amount } => {
                    if *amount < 0.0
                        || (!graph.resources.contains(resource) && !graph.initial_inventory.contains_key(resource))
                    {
                        return Err(BootstrapError::InvalidCandidate(candidates[index].id.clone()));
                    }
                    *injected.initial_inventory.entry(resource.clone()).or_insert(0.0) += *amount;
                }
                BootstrapItem::Equipment { kind } => {
                    if !graph.equipment_types.contains_key(kind) {
                        return Err(BootstrapError::InvalidCandidate(candidates[index].id.clone()));
                    }
                    injected.equipment.push(EquipmentInstance {
                        id: format!("bootstrap-{}-{}", index, injected.equipment.len()),
                        kind: kind.clone(),
                        health: graph.equipment_types[kind].initial_health.max(1.0),
                        verified: true,
                    });
                }
            }
        }
    }
    Ok(injected)
}

/// Enumerates candidate subsets in increasing size order up to `max_candidates`
/// and `max_subsets`, tests the target with structural closure, and keeps only
/// inclusion-minimal feasible solutions.
pub fn minimal_bootstraps(
    graph: &Hypergraph,
    target_capabilities: &BTreeSet<String>,
    candidates: &[BootstrapCandidate],
    max_subsets: u64,
) -> Result<SearchReport, BootstrapError> {
    if candidates.len() > 24 {
        return Err(BootstrapError::SearchLimit { limit: max_subsets });
    }
    let mut examined = 0u64;
    let mut feasible: Vec<(Vec<usize>, ClosureReport)> = Vec::new();
    let count = 1usize << candidates.len();
    for mask in 0usize..count {
        let subset: Vec<usize> = (0..candidates.len()).filter(|index| mask & (1 << index) != 0).collect();
        // A superset of an already minimal solution cannot be minimal.
        if feasible.iter().any(|(known, _)| known.iter().all(|item| subset.contains(item))) {
            continue;
        }
        examined += 1;
        if examined > max_subsets {
            return Err(BootstrapError::SearchLimit { limit: max_subsets });
        }
        let injected = apply_bundle(graph, candidates, &subset)?;
        let report = closure(&injected);
        if target_capabilities.is_subset(&report.capabilities) {
            feasible.push((subset, report));
        }
    }
    feasible.sort_by(|left, right| left.0.cmp(&right.0));
    let solutions = feasible
        .into_iter()
        .map(|(indices, report)| BootstrapSolution {
            candidate_ids: indices.iter().map(|index| candidates[*index].id.clone()).collect(),
            candidate_indices: indices,
            closure: report,
        })
        .collect();
    Ok(SearchReport { solutions, subsets_examined: examined })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn base(
        resources: &[&str],
        recipes: Vec<Recipe>,
        equipment: Vec<EquipmentInstance>,
        types: Vec<EquipmentType>,
    ) -> Hypergraph {
        Hypergraph {
            resources: resources.iter().map(|value| value.to_string()).collect(),
            equipment_types: types.into_iter().map(|kind| (kind.id.clone(), kind)).collect(),
            equipment,
            recipes,
            initial_inventory: BTreeMap::new(),
        }
    }

    fn recipe(id: &str, inputs: &[&str], outputs: &[&str]) -> Recipe {
        Recipe {
            id: id.into(),
            inputs: inputs.iter().map(|resource| Quantity { resource: resource.to_string(), amount: 1.0 }).collect(),
            outputs: outputs.iter().map(|resource| Quantity { resource: resource.to_string(), amount: 1.0 }).collect(),
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        }
    }

    fn lathe() -> EquipmentType {
        EquipmentType {
            id: "lathe".into(),
            capabilities: BTreeSet::from(["turn".into()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.1,
        }
    }

    #[test]
    fn single_equipment_bootstrap_is_found() {
        let mut make = recipe("make-shaft", &["bar"], &["shaft"]);
        make.requires_capabilities = BTreeSet::from(["turn".into()]);
        let graph = base(&["bar", "shaft"], vec![make], vec![], vec![lathe()]);
        graph.clone().validate().unwrap();
        let candidates = vec![BootstrapCandidate {
            id: "lathe-kit".into(),
            items: vec![BootstrapItem::Equipment { kind: "lathe".into() }],
        }];
        let report = minimal_bootstraps(&graph, &BTreeSet::from(["turn".into()]), &candidates, 100).unwrap();
        assert_eq!(report.solutions.len(), 1);
        assert_eq!(report.solutions[0].candidate_ids, vec!["lathe-kit".to_string()]);
        assert!(report.solutions[0].closure.capabilities.contains("turn"));
    }

    #[test]
    fn incomparable_kits_are_pruned_to_minimal() {
        let lathe_type = lathe();
        let mill_type = EquipmentType {
            id: "mill".into(),
            capabilities: BTreeSet::from(["mill".into()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.0,
        };
        let mut make_service = recipe("service", &[], &["service"]);
        make_service.requires_capabilities = BTreeSet::from(["turn".into()]);
        let graph = Hypergraph {
            resources: BTreeSet::from(["service".to_string()]),
            equipment_types: BTreeMap::from([(lathe_type.id.clone(), lathe_type), (mill_type.id.clone(), mill_type)]),
            equipment: vec![],
            recipes: vec![make_service],
            initial_inventory: BTreeMap::new(),
        };
        let candidates = vec![
            BootstrapCandidate {
                id: "kit-turn".into(),
                items: vec![BootstrapItem::Equipment { kind: "lathe".into() }],
            },
            BootstrapCandidate { id: "kit-mill".into(), items: vec![BootstrapItem::Equipment { kind: "mill".into() }] },
        ];
        let report = minimal_bootstraps(&graph, &BTreeSet::from(["turn".into()]), &candidates, 100).unwrap();
        assert_eq!(report.solutions.len(), 1);
        assert_eq!(report.solutions[0].candidate_ids, vec!["kit-turn".to_string()]);
    }

    #[test]
    fn no_solution_is_empty() {
        let graph = base(&["bar", "shaft"], vec![], vec![], vec![lathe()]);
        let candidates = vec![BootstrapCandidate {
            id: "wrong".into(),
            items: vec![BootstrapItem::Resource { resource: "bar".into(), amount: 1.0 }],
        }];
        let report = minimal_bootstraps(&graph, &BTreeSet::from(["turn".into()]), &candidates, 100).unwrap();
        assert!(report.solutions.is_empty());
        assert_eq!(report.subsets_examined, 2);
    }

    #[test]
    fn budget_exhaustion_is_not_infeasibility() {
        let graph = base(&["bar"], vec![], vec![], vec![lathe()]);
        let candidates: Vec<_> = (0..10)
            .map(|index| BootstrapCandidate {
                id: format!("c{index}"),
                items: vec![BootstrapItem::Resource { resource: "bar".into(), amount: 1.0 }],
            })
            .collect();
        let error = minimal_bootstraps(&graph, &BTreeSet::from(["turn".into()]), &candidates, 4).unwrap_err();
        assert_eq!(error, BootstrapError::SearchLimit { limit: 4 });
    }
}
