// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Opt-in strict wrapper around the legacy explicit-repair runner.
//!
//! The legacy engine is frozen by v57 certificates and does not reject failed
//! occupied assets. This new entry point pre-validates group occupancy (for
//! single-step tasks without robot alternatives) and then delegates to the
//! unchanged legacy runner.

use crate::engine::{run_engine_with_repair_group_native, EngineOptions, ExplicitRepairGroup, NativeEngineOutcome};
use crate::occupancy_v2::{validate_group_occupancy, validate_robot_alternatives};
use poie_ontology::model::Model;

pub fn run_engine_with_repair_group_native_strict(
    model: &Model,
    options: &EngineOptions,
    group: &ExplicitRepairGroup,
) -> Result<NativeEngineOutcome, String> {
    validate_group_occupancy(model, group)?;
    validate_robot_alternatives(model, group)?;
    run_engine_with_repair_group_native(model, options, group).map_err(|error| format!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ExplicitRepairTask;
    use crate::engine::RepairLifecycleMode;
    use poie_ontology::model::AssetStatus;
    use std::path::PathBuf;

    #[test]
    fn strict_runner_rejects_failed_occupied_asset_before_engine() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml");
        let mut model = Model::load(&path).expect("base08");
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
            group_id: "strict-group".into(),
            restoration_target: "lathe-1".into(),
            tasks: vec![ExplicitRepairTask {
                task_id: "t0".into(),
                process: process.id,
                duration_s: 10.0,
                robot_alternatives: vec![],
                requires: vec![],
                steps: vec![],
            }],
            lifecycle: RepairLifecycleMode::TaskRelease,
        };
        let options = EngineOptions {
            services: vec![],
            horizon_s: 3600.0,
            failures: vec![],
            resupplies: vec![],
            resources: vec![],
            alternative_pool: vec![],
            battery: None,
            load_kw: 0.0,
        };
        let error = run_engine_with_repair_group_native_strict(&model, &options, &group)
            .expect_err("strict runner must reject failed occupied asset");
        assert!(error.contains("occupied_asset_unavailable"), "{error}");
    }
}
