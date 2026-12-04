// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Independent step-level inventory ledger for explicit repair groups.

use crate::engine::ExplicitRepairGroup;
use poie_ontology::model::Model;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct StepLedgerEntry {
    pub task_id: String,
    pub step_index: usize,
    pub process: String,
    pub consumed: BTreeMap<String, f64>,
    pub produced: BTreeMap<String, f64>,
    pub inventory_after: BTreeMap<String, f64>,
}

/// Applies each explicit task step to a copy of the initial inventory. The
/// function fails closed on unknown processes or negative inventory.
pub fn simulate(
    model: &Model,
    group: &ExplicitRepairGroup,
    initial: &BTreeMap<String, f64>,
) -> Result<Vec<StepLedgerEntry>, String> {
    let mut inventory = initial.clone();
    let mut entries = Vec::new();
    for task in &group.tasks {
        let steps: Vec<(String, f64)> = if task.steps.is_empty() {
            vec![(task.process.clone(), task.duration_s)]
        } else {
            task.steps.iter().map(|step| (step.process.clone(), step.duration_s)).collect()
        };
        for (step_index, (process_id, _)) in steps.iter().enumerate() {
            let process = model
                .processes
                .iter()
                .find(|process| process.id == *process_id)
                .ok_or_else(|| format!("unknown process {process_id}"))?;
            let mut consumed = BTreeMap::new();
            let mut produced = BTreeMap::new();
            for flow in &process.inputs {
                let amount = flow.si;
                let available = inventory.get(&flow.resource).copied().unwrap_or(0.0);
                if available + 1e-9 < amount {
                    return Err(format!("insufficient {} for {process_id}", flow.resource));
                }
                *inventory.entry(flow.resource.clone()).or_insert(0.0) -= amount;
                *consumed.entry(flow.resource.clone()).or_insert(0.0) += amount;
            }
            for flow in &process.outputs {
                let amount = flow.si * process.yield_fraction_for(&flow.resource);
                *inventory.entry(flow.resource.clone()).or_insert(0.0) += amount;
                *produced.entry(flow.resource.clone()).or_insert(0.0) += amount;
            }
            entries.push(StepLedgerEntry {
                task_id: task.task_id.clone(),
                step_index,
                process: process_id.clone(),
                consumed,
                produced,
                inventory_after: inventory.clone(),
            });
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ExplicitRepairTask, RepairLifecycleMode};

    fn model() -> Model {
        Model::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml"))
            .unwrap()
    }
    fn group(steps: Vec<(&str, f64)>) -> ExplicitRepairGroup {
        ExplicitRepairGroup {
            group_id: "g".into(),
            restoration_target: "pump-p1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks: vec![ExplicitRepairTask {
                task_id: "t".into(),
                process: "replace-sleeve-p1".into(),
                duration_s: 1.0,
                robot_alternatives: vec![],
                requires: vec![],
                steps: steps
                    .into_iter()
                    .map(|(process, duration_s)| crate::engine::ExplicitTaskStep {
                        process: process.into(),
                        duration_s,
                    })
                    .collect(),
            }],
        }
    }
    #[test]
    fn step_inputs_and_outputs_are_applied() {
        let model = model();
        let mut initial = BTreeMap::new();
        let process = model.processes.iter().find(|process| process.id == "replace-sleeve-p1").unwrap();
        for flow in &process.inputs {
            initial.insert(flow.resource.clone(), flow.si);
        }
        let entries = simulate(&model, &group(vec![("replace-sleeve-p1", 1.0)]), &initial).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].inventory_after.is_empty());
    }
    #[test]
    fn insufficient_input_fails_closed() {
        let model = model();
        let mut initial = BTreeMap::new();
        let process = model.processes.iter().find(|process| process.id == "replace-sleeve-p1").unwrap();
        for flow in &process.inputs {
            initial.insert(flow.resource.clone(), 0.0);
        }
        assert!(simulate(&model, &group(vec![("replace-sleeve-p1", 1.0)]), &initial).is_err());
    }
    #[test]
    fn unknown_process_is_rejected() {
        let model = model();
        assert!(simulate(&model, &group(vec![("missing-process", 1.0)]), &BTreeMap::new()).is_err());
    }
}
