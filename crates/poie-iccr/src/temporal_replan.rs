// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 / Gate 4 slice: continuous-time planning and replanning loop. A plan
//! is executed step by step against a timeline; when an exogenous equipment
//! failure interrupts a step, the loop removes the failed equipment kind and
//! replans the remaining target from current inventory. Without replanning the
//! same timeline stops at the first interruption.

use crate::model::Hypergraph;
use crate::production_plan::plan_production_from;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquipmentFailure {
    pub at_s: f64,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TemporalOutcome {
    pub completed: bool,
    pub target_output: f64,
    pub elapsed_s: f64,
    pub replans: u32,
    pub interruptions: u32,
}

pub fn run_temporal_plan(
    graph: &Hypergraph,
    targets: &BTreeMap<String, u64>,
    initial_equipment: &BTreeSet<String>,
    failures: &[EquipmentFailure],
    replan: bool,
    max_replans: u32,
) -> Result<TemporalOutcome, String> {
    let mut inventory = graph.initial_inventory.clone();
    let mut equipment = initial_equipment.clone();
    let mut now = 0.0f64;
    let mut replans = 0u32;
    let mut interruptions = 0u32;
    let mut failures: Vec<EquipmentFailure> = failures.to_vec();
    failures.sort_by(|left, right| left.at_s.total_cmp(&right.at_s));

    let target_output = |inventory: &BTreeMap<String, f64>| -> f64 {
        targets
            .iter()
            .map(|(resource, need)| (inventory.get(resource).copied().unwrap_or(0.0) / (*need).max(1) as f64).min(1.0))
            .fold(1.0, f64::min)
    };
    let settled = |inventory: &BTreeMap<String, f64>| -> bool {
        targets.iter().all(|(resource, need)| inventory.get(resource).copied().unwrap_or(0.0) + 1e-9 >= *need as f64)
    };
    let apply_failures =
        |equipment: &mut BTreeSet<String>, now: f64, since: Option<f64>, failures: &[EquipmentFailure]| -> usize {
            let mut applied = 0;
            for failure in failures {
                // Only failures whose time falls in the interval since the last
                // check may fire. A stale event from before a replan (when the kind
                // was absent) must not remove equipment created afterwards.
                if since.is_some_and(|since| failure.at_s <= since + 1e-9) {
                    continue;
                }
                if failure.at_s <= now + 1e-9 && equipment.remove(&failure.kind) {
                    applied += 1;
                }
            }
            applied
        };
    let mut failures_applied_through: Option<f64> = None;

    loop {
        let _ = apply_failures(&mut equipment, now, failures_applied_through, &failures);
        failures_applied_through = Some(now);
        if settled(&inventory) {
            return Ok(TemporalOutcome {
                completed: true,
                target_output: target_output(&inventory),
                elapsed_s: now,
                replans,
                interruptions,
            });
        }
        let steps = match plan_production_from(graph, targets, 32, Some(&inventory), Some(&equipment)) {
            Ok(steps) => steps,
            Err(_error) => {
                return Ok(TemporalOutcome {
                    completed: false,
                    target_output: target_output(&inventory),
                    elapsed_s: now,
                    replans,
                    interruptions,
                });
            }
        };
        let mut interrupted = false;
        for step in &steps {
            let recipe = graph
                .recipes
                .iter()
                .find(|recipe| recipe.id == step.recipe)
                .ok_or_else(|| format!("planned recipe {} missing from graph", step.recipe))?;
            let run_duration = recipe.duration_s.max(0.0);
            for _ in 0..step.runs {
                // A failure scheduled for an equipment kind that is not present
                // at that moment is not an interruption of this run.
                let next_failure = failures.iter().find(|failure| {
                    equipment.contains(&failure.kind)
                        && failure.at_s > now + 1e-9
                        && failure.at_s <= now + run_duration + 1e-9
                });
                if let Some(failure) = next_failure {
                    now = failure.at_s;
                    failures_applied_through = Some(now);
                    equipment.remove(&failure.kind);
                    interruptions += 1;
                    interrupted = true;
                    break;
                }
                for input in &recipe.inputs {
                    *inventory.entry(input.resource.clone()).or_insert(0.0) -= input.amount;
                }
                for output in &recipe.outputs {
                    *inventory.entry(output.resource.clone()).or_insert(0.0) += output.amount;
                }
                for equipment_output in &recipe.outputs_equipment {
                    if equipment_output.verified_on_completion {
                        equipment.insert(equipment_output.kind.clone());
                    }
                }
                now += run_duration;
            }
            if interrupted {
                break;
            }
        }
        if interrupted {
            if !replan || replans >= max_replans {
                return Ok(TemporalOutcome {
                    completed: false,
                    target_output: target_output(&inventory),
                    elapsed_s: now,
                    replans,
                    interruptions,
                });
            }
            replans += 1;
            continue;
        }
        // Plan finished; if the target is still not settled the planner could
        // not close the gap and we stop with an incomplete outcome.
        return Ok(TemporalOutcome {
            completed: settled(&inventory),
            target_output: target_output(&inventory),
            elapsed_s: now,
            replans,
            interruptions,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AssetOutput, EquipmentInstance, EquipmentType, Quantity, Recipe};

    fn recipe(id: &str, inputs: &[(&str, f64)], outputs: &[(&str, f64)], duration: f64) -> Recipe {
        Recipe {
            id: id.into(),
            inputs: inputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs: outputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: duration,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        }
    }

    fn graph() -> Hypergraph {
        let mut make_b = recipe("make-press-b", &[("steel", 2.0)], &[], 10.0);
        make_b.outputs_equipment = vec![AssetOutput { kind: "press-b".into(), count: 1, verified_on_completion: true }];
        let mut stamp = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)], 10.0);
        stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
        let press_a = EquipmentType {
            id: "press-a".into(),
            capabilities: BTreeSet::from(["stamp".into()]),
            initial_health: 1.0,
            min_health: 0.2,
            wear_per_use: 0.0,
        };
        let press_b = EquipmentType { id: "press-b".into(), ..press_a.clone() };
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([("press-a".to_string(), press_a), ("press-b".to_string(), press_b)]),
            equipment: vec![EquipmentInstance {
                id: "press-a-1".into(),
                kind: "press-a".into(),
                health: 1.0,
                verified: true,
            }],
            recipes: vec![recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)], 5.0), make_b, stamp],
            initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
        }
    }

    #[test]
    fn mid_run_failure_triggers_replan_and_completes() {
        let graph = graph();
        let targets = BTreeMap::from([("part".to_string(), 2)]);
        let initial = BTreeSet::from(["press-a".to_string()]);
        let failures = vec![EquipmentFailure { at_s: 25.0, kind: "press-a".into() }];
        let replanned = run_temporal_plan(&graph, &targets, &initial, &failures, true, 3).expect("run");
        assert!(replanned.completed, "{replanned:?}");
        assert_eq!(replanned.interruptions, 1);
        assert_eq!(replanned.replans, 1);
        assert_eq!(replanned.target_output, 1.0);
        assert!(replanned.elapsed_s > 25.0);

        eprintln!(
            "plan={:?}",
            plan_production_from(&graph, &targets, 32, Some(&graph.initial_inventory), Some(&initial))
        );
        let without = run_temporal_plan(&graph, &targets, &initial, &failures, false, 3).expect("run");
        eprintln!("without={without:?}");
        assert!(!without.completed, "{without:?}");
        assert_eq!(without.interruptions, 1);
        assert_eq!(without.replans, 0);
        assert_eq!(without.target_output, 0.5);
        assert_eq!(without.elapsed_s, 25.0);
    }

    #[test]
    fn replan_budget_exhaustion_stops_incomplete() {
        let graph = graph();
        let targets = BTreeMap::from([("part".to_string(), 2)]);
        let initial = BTreeSet::from(["press-a".to_string()]);
        let failures = vec![
            EquipmentFailure { at_s: 25.0, kind: "press-a".into() },
            EquipmentFailure { at_s: 35.0, kind: "press-b".into() },
        ];
        let outcome = run_temporal_plan(&graph, &targets, &initial, &failures, true, 0).expect("run");
        assert!(!outcome.completed);
        assert_eq!(outcome.replans, 0);
    }
    #[test]
    fn failure_of_absent_equipment_kind_does_not_interrupt() {
        let graph = graph();
        let targets = BTreeMap::from([("part".to_string(), 2)]);
        let initial = BTreeSet::from(["press-a".to_string()]);
        // press-z never exists; this failure event must not interrupt a run.
        let failures = vec![EquipmentFailure { at_s: 25.0, kind: "press-z".into() }];
        let outcome = run_temporal_plan(&graph, &targets, &initial, &failures, false, 3).expect("run");
        assert!(outcome.completed, "{outcome:?}");
        assert_eq!(outcome.interruptions, 0);
        assert_eq!(outcome.target_output, 1.0);
    }
    #[test]
    fn stale_failure_before_replan_does_not_remove_new_equipment() {
        let graph = graph();
        let targets = BTreeMap::from([("part".to_string(), 2)]);
        let initial = BTreeSet::from(["press-a".to_string()]);
        let failures = vec![
            EquipmentFailure { at_s: 15.0, kind: "press-b".into() },
            EquipmentFailure { at_s: 25.0, kind: "press-a".into() },
        ];
        let outcome = run_temporal_plan(&graph, &targets, &initial, &failures, true, 3).expect("run");
        assert!(outcome.completed, "{outcome:?}");
        assert_eq!(outcome.target_output, 1.0);
    }
}
