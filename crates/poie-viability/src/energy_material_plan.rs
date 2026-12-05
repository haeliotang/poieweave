// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Joint step-level material and energy planning for explicit groups.

use crate::engine::ExplicitRepairGroup;
use poie_ontology::model::Model;
use std::collections::BTreeMap;

pub fn initial_inventory(model: &Model) -> BTreeMap<String, f64> {
    crate::survival::initial_inventory(model)
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepEnergy {
    pub task_id: String,
    pub step_index: usize,
    pub process: String,
    pub energy_j: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JointPlan {
    pub final_materials: BTreeMap<String, f64>,
    pub energy_required_j: f64,
    pub step_energy: Vec<StepEnergy>,
}

pub fn plan(model: &Model, group: &ExplicitRepairGroup, initial: &BTreeMap<String, f64>) -> Result<JointPlan, String> {
    let mut materials = initial.clone();
    let mut step_energy = Vec::new();
    let mut energy_required_j = 0.0;
    for task in &group.tasks {
        let steps: Vec<String> = if task.steps.is_empty() {
            vec![task.process.clone()]
        } else {
            task.steps.iter().map(|step| step.process.clone()).collect()
        };
        for (step_index, process_id) in steps.iter().enumerate() {
            let process = model
                .processes
                .iter()
                .find(|process| process.id == *process_id)
                .ok_or_else(|| format!("unknown process {process_id}"))?;
            let mut step_j = 0.0;
            for flow in &process.inputs {
                if flow.resource == "electric-energy" {
                    step_j += flow.si;
                    energy_required_j += flow.si;
                    continue;
                }
                let available = materials.get(&flow.resource).copied().unwrap_or(0.0);
                if available + 1e-9 < flow.si {
                    return Err(format!("insufficient {} for {process_id}", flow.resource));
                }
                *materials.entry(flow.resource.clone()).or_insert(0.0) -= flow.si;
            }
            for flow in &process.outputs {
                if flow.resource == "electric-energy" {
                    continue;
                }
                *materials.entry(flow.resource.clone()).or_insert(0.0) +=
                    flow.si * process.yield_fraction_for(&flow.resource);
            }
            step_energy.push(StepEnergy {
                task_id: task.task_id.clone(),
                step_index,
                process: process_id.clone(),
                energy_j: step_j,
            });
        }
    }
    Ok(JointPlan { final_materials: materials, energy_required_j, step_energy })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ExplicitRepairTask, RepairLifecycleMode};
    use crate::survival::initial_inventory;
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
    fn joint_plan_counts_energy_and_materials() {
        let model = model();
        let initial = initial_inventory(&model);
        let joint = plan(&model, &group(), &initial).unwrap();
        assert!(joint.energy_required_j > 0.0);
        assert!(joint.final_materials.get("worn-sleeve-p1").copied().unwrap_or(0.0) > 0.0);
        assert!(
            (joint.final_materials.get("sleeve-p1").copied().unwrap_or(1.0))
                < initial.get("sleeve-p1").copied().unwrap_or(1.0)
        );
    }
    #[test]
    fn insufficient_material_fails_closed() {
        let mut initial = initial_inventory(&model());
        initial.insert("sleeve-p1".into(), 0.0);
        assert!(plan(&model(), &group(), &initial).is_err());
    }
}
