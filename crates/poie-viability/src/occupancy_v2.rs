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
}
