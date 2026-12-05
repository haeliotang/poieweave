// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Material-flow planning for explicit repair groups. Energy is excluded; it
//! is owned by the engine's energy ledger.

use crate::engine::ExplicitRepairGroup;
use poie_ontology::model::Model;
use std::collections::BTreeMap;

pub fn material_inventory(
    model: &Model,
    group: &ExplicitRepairGroup,
    initial: &BTreeMap<String, f64>,
) -> Result<BTreeMap<String, f64>, String> {
    let mut inventory = initial.clone();
    for task in &group.tasks {
        let steps: Vec<String> = if task.steps.is_empty() {
            vec![task.process.clone()]
        } else {
            task.steps.iter().map(|step| step.process.clone()).collect()
        };
        for process_id in steps {
            let process = model
                .processes
                .iter()
                .find(|process| process.id == process_id)
                .ok_or_else(|| format!("unknown process {process_id}"))?;
            for flow in &process.inputs {
                if flow.resource == "electric-energy" {
                    continue;
                }
                let available = inventory.get(&flow.resource).copied().unwrap_or(0.0);
                if available + 1e-9 < flow.si {
                    return Err(format!("insufficient {} for {process_id}", flow.resource));
                }
                *inventory.entry(flow.resource.clone()).or_insert(0.0) -= flow.si;
            }
            for flow in &process.outputs {
                if flow.resource == "electric-energy" {
                    continue;
                }
                *inventory.entry(flow.resource.clone()).or_insert(0.0) +=
                    flow.si * process.yield_fraction_for(&flow.resource);
            }
        }
    }
    Ok(inventory)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ExplicitRepairTask, RepairLifecycleMode};
    use std::path::Path;
    fn model() -> Model {
        Model::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml")).unwrap()
    }
    fn group() -> ExplicitRepairGroup {
        ExplicitRepairGroup {
            group_id: "g".into(),
            restoration_target: "pump-p1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks: vec![ExplicitRepairTask {
                task_id: "T".into(),
                process: "replace-sleeve-p1".into(),
                duration_s: 10800.0,
                robot_alternatives: vec![],
                requires: vec![],
                steps: vec![],
            }],
        }
    }
    #[test]
    fn material_flows_are_applied_without_energy() {
        let mut initial = BTreeMap::new();
        initial.insert("sleeve-p1".to_string(), 1.0);
        initial.insert("grease".to_string(), 1.0);
        initial.insert("electric-energy".to_string(), 5.0);
        let after = material_inventory(&model(), &group(), &initial).unwrap();
        assert!((after["sleeve-p1"] - 0.0).abs() < 1e-9);
        assert!((after["grease"] - 0.95).abs() < 1e-9);
        assert!((after["worn-sleeve-p1"] - 1.0).abs() < 1e-9);
        assert!((after["electric-energy"] - 5.0).abs() < 1e-9);
    }
    #[test]
    fn insufficient_material_fails_closed() {
        let mut initial = BTreeMap::new();
        initial.insert("sleeve-p1".to_string(), 0.0);
        assert!(material_inventory(&model(), &group(), &initial).is_err());
    }
    #[test]
    fn unknown_process_is_rejected() {
        let mut group = group();
        group.tasks[0].process = "missing-process".into();
        assert!(material_inventory(&model(), &group, &BTreeMap::new()).is_err());
    }
}
