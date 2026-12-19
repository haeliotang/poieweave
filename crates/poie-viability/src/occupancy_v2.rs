// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strict task-occupancy validation for ICCR-III.
//!
//! Legacy `engine.rs` is frozen by v57 certificates and does not reject failed
//! occupied assets. This new module fixes the check for new engine versions:
//! every occupied asset actually used by the firing must exist, be Available,
//! meet min_health and satisfy process capacity. When a task supplies explicit
//! `task_resources`, occupied ids outside that set are treated as replaced by
//! the chosen alternative (e.g. robot substitution).

use crate::engine::ExplicitRepairGroup;
use poie_ontology::model::{AssetStatus, Model, Process};
use std::collections::BTreeSet;

pub fn validate_task_occupancy(
    model: &Model,
    process: &Process,
    task_resources: Option<&BTreeSet<String>>,
) -> Result<Vec<String>, String> {
    let required_capacity = model.process_capacity_required.get(&process.id).copied().unwrap_or(1);
    let mut used = Vec::new();
    for occupied in &process.occupies {
        if task_resources.is_some_and(|allowed| !allowed.contains(occupied)) {
            // Explicit alternative chosen for this task; original occupied id is
            // not part of this firing.
            continue;
        }
        let Some(asset) = model.assets.get(occupied) else {
            return Err(format!("occupied_asset_unknown: process {} occupies {occupied}", process.id));
        };
        if asset.status != AssetStatus::Available {
            return Err(format!(
                "occupied_asset_unavailable: process {} occupies {occupied} in status {:?}",
                process.id, asset.status
            ));
        }
        let (health, min_health) =
            model.asset_health.get(occupied).map(|entry| (entry.health, entry.min_health)).unwrap_or((1.0, 0.0));
        if health + 1e-9 < min_health {
            return Err(format!(
                "occupied_asset_unhealthy: process {} occupies {occupied} with health {health} < min {min_health}",
                process.id
            ));
        }
        if asset.capacity < required_capacity {
            return Err(format!(
                "capacity_missing: process {} occupies {occupied} with capacity {} < required {required_capacity}",
                process.id, asset.capacity
            ));
        }
        used.push(occupied.clone());
    }
    Ok(used)
}

/// Validate occupancy for a group's single-step tasks without explicit robot
/// alternatives. Tasks with robot_alternatives are left to the scheduler (the
/// chosen alternative is only known at execution time).
pub fn validate_group_occupancy(model: &Model, group: &ExplicitRepairGroup) -> Result<(), String> {
    for task in &group.tasks {
        if !task.robot_alternatives.is_empty() || !task.steps.is_empty() {
            continue;
        }
        let Some(process) = model.processes.iter().find(|process| process.id == task.process) else {
            return Err(format!("unknown process {} in task {}", task.process, task.task_id));
        };
        validate_task_occupancy(model, process, None)?;
    }
    Ok(())
}

/// For tasks with robot_alternatives, at least one listed alternative must be
/// a usable asset (Available and health >= min_health). Non-alternative
/// occupied assets are checked by `validate_group_occupancy`.
pub fn validate_robot_alternatives(model: &Model, group: &ExplicitRepairGroup) -> Result<(), String> {
    for task in &group.tasks {
        if task.robot_alternatives.is_empty() {
            continue;
        }
        let usable = task.robot_alternatives.iter().any(|id| {
            model.assets.get(id).is_some_and(|asset| {
                if asset.status != AssetStatus::Available {
                    return false;
                }
                let (health, min_health) =
                    model.asset_health.get(id).map(|entry| (entry.health, entry.min_health)).unwrap_or((1.0, 0.0));
                health + 1e-9 >= min_health
            })
        });
        if !usable {
            return Err(format!(
                "no_usable_robot_alternative: task {} has no Available healthy alternative",
                task.task_id
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn base08() -> Model {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml");
        Model::load(&path).expect("base08")
    }

    #[test]
    fn strict_occupancy_rejects_failed_occupied_asset_and_allows_explicit_alternative() {
        let model = base08();
        let process = model
            .processes
            .iter()
            .find(|process| {
                process.occupies.contains(&"lathe-1".to_string()) && process.occupies.contains(&"gauge-1".to_string())
            })
            .expect("process occupying lathe-1 and gauge-1")
            .clone();
        let mut degraded = model;
        degraded.assets.get_mut("lathe-1").unwrap().status = AssetStatus::Failed;
        let error = validate_task_occupancy(&degraded, &process, None).expect_err("failed occupied asset must reject");
        assert!(error.contains("occupied_asset_unavailable"), "{error}");
        // A task that explicitly replaces lathe-1 with a chosen alternative may proceed.
        let replacement = BTreeSet::from(["gauge-1".to_string()]);
        let used = validate_task_occupancy(&degraded, &process, Some(&replacement)).expect("alternative allowed");
        assert_eq!(used, vec!["gauge-1".to_string()]);
    }
    #[test]
    fn group_validation_rejects_task_occupying_failed_asset() {
        let mut model = base08();
        let process = model
            .processes
            .iter()
            .find(|process| {
                process.occupies.contains(&"lathe-1".to_string()) && process.occupies.contains(&"gauge-1".to_string())
            })
            .expect("process")
            .clone();
        model.assets.get_mut("lathe-1").unwrap().status = AssetStatus::Failed;
        let group = ExplicitRepairGroup {
            group_id: "g".into(),
            restoration_target: "lathe-1".into(),
            tasks: vec![crate::engine::ExplicitRepairTask {
                task_id: "t0".into(),
                process: process.id.clone(),
                duration_s: 10.0,
                robot_alternatives: vec![],
                requires: vec![],
                steps: vec![],
            }],
            lifecycle: crate::engine::RepairLifecycleMode::TaskRelease,
        };
        let error = validate_group_occupancy(&model, &group).expect_err("failed lathe must reject");
        assert!(error.contains("occupied_asset_unavailable"), "{error}");
    }
    #[test]
    fn robot_alternative_validation_requires_a_usable_alternative() {
        let model = base08();
        let mut group = ExplicitRepairGroup {
            group_id: "g".into(),
            restoration_target: "lathe-1".into(),
            tasks: vec![crate::engine::ExplicitRepairTask {
                task_id: "t0".into(),
                process: model.processes.iter().find(|process| !process.occupies.is_empty()).unwrap().id.clone(),
                duration_s: 10.0,
                robot_alternatives: vec!["ghost-robot".into()],
                requires: vec![],
                steps: vec![],
            }],
            lifecycle: crate::engine::RepairLifecycleMode::TaskRelease,
        };
        assert!(validate_robot_alternatives(&model, &group).is_err());
        group.tasks[0].robot_alternatives = vec!["robot-m1".into()];
        assert!(validate_robot_alternatives(&model, &group).is_ok());
    }
}
