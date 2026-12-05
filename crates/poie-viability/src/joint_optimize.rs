// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Chooses a repair-group variant by minimum process energy subject to
//! material feasibility. Planning-time only; not an execution optimizer.

use crate::energy_material_plan::{self, JointPlan};
use crate::engine::ExplicitRepairGroup;
use poie_ontology::model::Model;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Optimized {
    pub index: usize,
    pub plan: JointPlan,
}

pub fn choose(
    model: &Model,
    candidates: &[ExplicitRepairGroup],
    initial_inventory: &BTreeMap<String, f64>,
) -> Result<Optimized, String> {
    let mut best: Option<Optimized> = None;
    let mut rejected = 0usize;
    for (index, candidate) in candidates.iter().enumerate() {
        let Ok(plan) = energy_material_plan::plan(model, candidate, initial_inventory) else {
            rejected += 1;
            continue;
        };
        if plan.final_materials.values().any(|quantity| *quantity < -1e-9) {
            rejected += 1;
            continue;
        }
        match &best {
            Some(current) if current.plan.energy_required_j <= plan.energy_required_j => {}
            _ => best = Some(Optimized { index, plan }),
        }
    }
    best.ok_or_else(|| format!("no feasible candidate ({rejected} rejected)"))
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
    fn group(process: &str) -> ExplicitRepairGroup {
        ExplicitRepairGroup {
            group_id: "g".into(),
            restoration_target: "pump-p1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks: vec![ExplicitRepairTask {
                task_id: "T".into(),
                process: process.into(),
                duration_s: 10800.0,
                robot_alternatives: vec![],
                requires: vec![],
                steps: vec![],
            }],
        }
    }
    #[test]
    fn picks_minimum_energy_feasible_candidate() {
        let model = model();
        let initial = initial_inventory(&model);
        let candidates = vec![group("turn-sleeve-p1"), group("replace-sleeve-p1")];
        let chosen = choose(&model, &candidates, &initial).unwrap();
        assert_eq!(chosen.index, 1);
    }
    #[test]
    fn infeasible_candidates_are_skipped() {
        let model = model();
        let mut initial = initial_inventory(&model);
        initial.clear();
        let candidates = vec![group("replace-sleeve-p1")];
        assert!(choose(&model, &candidates, &initial).is_err());
    }
    #[test]
    fn ties_keep_first_candidate() {
        let model = model();
        let initial = initial_inventory(&model);
        let candidates = vec![group("replace-sleeve-p1"), group("replace-sleeve-p1")];
        assert_eq!(choose(&model, &candidates, &initial).unwrap().index, 0);
    }
}
