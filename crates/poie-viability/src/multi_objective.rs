// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Weighted multi-objective planning-time selection over energy, duration and
//! material consumption. Not a proof of global optimality.

use crate::energy_material_plan;
use crate::engine::ExplicitRepairGroup;
use poie_ontology::model::Model;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    pub energy: f64,
    pub duration: f64,
    pub material: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scored {
    pub index: usize,
    pub score: f64,
    pub energy_j: f64,
    pub duration_s: f64,
    pub material_used: f64,
}

pub fn choose(
    model: &Model,
    candidates: &[ExplicitRepairGroup],
    initial_inventory: &BTreeMap<String, f64>,
    weights: Weights,
) -> Result<Scored, String> {
    if weights.energy < 0.0 || weights.duration < 0.0 || weights.material < 0.0 {
        return Err("negative objective weight".into());
    }
    let mut best: Option<Scored> = None;
    for (index, candidate) in candidates.iter().enumerate() {
        let Ok(plan) = energy_material_plan::plan(model, candidate, initial_inventory) else {
            continue;
        };
        if plan.final_materials.values().any(|quantity| *quantity < -1e-9) {
            continue;
        }
        let duration_s: f64 = candidate.tasks.iter().map(|task| task.duration_s).sum();
        let material_used: f64 = initial_inventory
            .iter()
            .filter(|(resource, _)| resource.as_str() != "electric-energy")
            .map(|(resource, before)| {
                (before - plan.final_materials.get(resource).copied().unwrap_or(*before)).max(0.0)
            })
            .sum();
        let score =
            weights.energy * plan.energy_required_j + weights.duration * duration_s + weights.material * material_used;
        match &best {
            Some(current) if current.score <= score => {}
            _ => best = Some(Scored { index, score, energy_j: plan.energy_required_j, duration_s, material_used }),
        }
    }
    best.ok_or_else(|| "no feasible candidate".into())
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
    fn energy_weight_prefers_low_energy() {
        let model = model();
        let initial = initial_inventory(&model);
        let candidates = vec![group("turn-sleeve-p1", 1.0), group("replace-sleeve-p1", 3.0)];
        let chosen =
            choose(&model, &candidates, &initial, Weights { energy: 1.0, duration: 0.0, material: 0.0 }).unwrap();
        assert_eq!(chosen.index, 1);
    }
    #[test]
    fn duration_weight_can_flip_choice() {
        let model = model();
        let initial = initial_inventory(&model);
        let candidates = vec![group("turn-sleeve-p1", 1.0), group("replace-sleeve-p1", 100.0)];
        let chosen =
            choose(&model, &candidates, &initial, Weights { energy: 0.0, duration: 1.0, material: 0.0 }).unwrap();
        assert_eq!(chosen.index, 0);
    }
    #[test]
    fn negative_weight_is_rejected() {
        let model = model();
        let initial = initial_inventory(&model);
        assert!(choose(&model, &[], &initial, Weights { energy: -1.0, duration: 0.0, material: 0.0 }).is_err());
    }
}
