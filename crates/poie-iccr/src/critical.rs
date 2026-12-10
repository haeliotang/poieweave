// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 slice: single-point failure and minimal cut analysis over verified
//! equipment and capabilities. This is an observational analysis, not a
//! general cut-set optimizer.

use crate::closure::closure;
use crate::model::Hypergraph;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutAnalysis {
    /// Equipment instance ids whose individual removal loses the target.
    pub critical_equipment: Vec<String>,
    /// Capabilities whose removal from every equipment type loses the target.
    pub critical_capabilities: Vec<String>,
}

pub fn single_point_failures(graph: &Hypergraph, target: &BTreeSet<String>) -> CutAnalysis {
    let baseline = closure(graph);
    if !target.is_subset(&baseline.capabilities) {
        return CutAnalysis { critical_equipment: vec![], critical_capabilities: vec![] };
    }
    let mut critical_equipment = Vec::new();
    for instance in &graph.equipment {
        if !graph.equipment_available(&instance.kind) {
            continue;
        }
        let mut reduced = graph.clone();
        reduced.equipment.retain(|item| item.id != instance.id);
        if !target.is_subset(&closure(&reduced).capabilities) {
            critical_equipment.push(instance.id.clone());
        }
    }
    let mut capabilities = BTreeSet::new();
    for kind in graph.equipment_types.values() {
        capabilities.extend(kind.capabilities.iter().cloned());
    }
    let mut critical_capabilities = Vec::new();
    for capability in capabilities {
        let mut reduced = graph.clone();
        for kind in reduced.equipment_types.values_mut() {
            kind.capabilities.remove(&capability);
        }
        if !target.is_subset(&closure(&reduced).capabilities) {
            critical_capabilities.push(capability);
        }
    }
    CutAnalysis { critical_equipment, critical_capabilities }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EquipmentInstance, EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn lathe() -> EquipmentType {
        EquipmentType {
            id: "lathe".into(),
            capabilities: BTreeSet::from(["turn".into()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.1,
        }
    }

    fn graph(instances: Vec<EquipmentInstance>) -> Hypergraph {
        Hypergraph {
            resources: BTreeSet::from(["bar".to_string(), "shaft".to_string()]),
            equipment_types: BTreeMap::from([("lathe".to_string(), lathe())]),
            equipment: instances,
            recipes: vec![Recipe {
                id: "turn-shaft".into(),
                inputs: vec![Quantity { resource: "bar".into(), amount: 1.0 }],
                outputs: vec![Quantity { resource: "shaft".into(), amount: 1.0 }],
                outputs_equipment: vec![],
                requires_capabilities: BTreeSet::from(["turn".into()]),
                requires_equipment: vec![],
                duration_s: 1.0,
                energy_j: 0.0,
                waste: vec![],
                verified: true,
            }],
            initial_inventory: BTreeMap::from([("bar".to_string(), 1.0)]),
        }
    }

    fn instance(id: &str) -> EquipmentInstance {
        EquipmentInstance { id: id.into(), kind: "lathe".into(), health: 1.0, verified: true }
    }

    #[test]
    fn single_equipment_is_critical() {
        let analysis = single_point_failures(&graph(vec![instance("l1")]), &BTreeSet::from(["turn".into()]));
        assert_eq!(analysis.critical_equipment, vec!["l1".to_string()]);
        assert_eq!(analysis.critical_capabilities, vec!["turn".to_string()]);
    }

    #[test]
    fn redundant_equipment_is_not_critical() {
        let analysis =
            single_point_failures(&graph(vec![instance("l1"), instance("l2")]), &BTreeSet::from(["turn".into()]));
        assert!(analysis.critical_equipment.is_empty());
        assert_eq!(analysis.critical_capabilities, vec!["turn".to_string()]);
    }

    #[test]
    fn unmet_target_has_no_cut_claims() {
        let analysis = single_point_failures(&graph(vec![]), &BTreeSet::from(["turn".into()]));
        assert!(analysis.critical_equipment.is_empty());
        assert!(analysis.critical_capabilities.is_empty());
    }
}
