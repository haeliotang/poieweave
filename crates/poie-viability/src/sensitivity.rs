// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Weight-grid sensitivity sweep for multi-objective group selection.

use crate::engine::ExplicitRepairGroup;
use crate::multi_objective::{self, Weights};
use poie_ontology::model::Model;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub energy_weight: f64,
    pub duration_weight: f64,
    pub chosen_index: usize,
}

pub fn sweep(
    model: &Model,
    candidates: &[ExplicitRepairGroup],
    initial_inventory: &BTreeMap<String, f64>,
    energy_weights: &[f64],
    duration_weights: &[f64],
) -> Result<Vec<Point>, String> {
    let mut points = Vec::new();
    for &energy_weight in energy_weights {
        for &duration_weight in duration_weights {
            let chosen = multi_objective::choose(
                model,
                candidates,
                initial_inventory,
                Weights { energy: energy_weight, duration: duration_weight, material: 0.0 },
            )?;
            points.push(Point { energy_weight, duration_weight, chosen_index: chosen.index });
        }
    }
    Ok(points)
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
    fn group(process: &str, duration_s: f64) -> ExplicitRepairGroup {
        ExplicitRepairGroup {
            group_id: "g".into(),
            restoration_target: "pump-p1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks: vec![ExplicitRepairTask {
                task_id: "T".into(),
                process: process.into(),
                duration_s,
                robot_alternatives: vec![],
                requires: vec![],
                steps: vec![],
            }],
        }
    }
    #[test]
    fn grid_contains_both_choices() {
        let model = model();
        let initial = initial_inventory(&model);
        let candidates = vec![group("turn-sleeve-p1", 1.0), group("replace-sleeve-p1", 100.0)];
        let points = sweep(&model, &candidates, &initial, &[0.0, 1.0], &[0.0, 1.0]).unwrap();
        assert_eq!(points.len(), 4);
        assert!(points.iter().any(|point| point.chosen_index == 0));
        assert!(points.iter().any(|point| point.chosen_index == 1));
    }
    #[test]
    fn empty_grid_is_empty() {
        let model = model();
        let initial = initial_inventory(&model);
        assert!(sweep(&model, &[], &initial, &[], &[]).unwrap().is_empty());
    }
}
