// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8: single-command user-network runner. Validates a user model,
//! plans a target, and executes the plan through the canonical engine.
use poie_iccr::model_graph::{available_equipment_kinds, graph_from_model};
use poie_iccr::production_plan::plan_production_from;
use poie_ontology::model::Model;
use poie_viability::engine::{
    EngineOptions, EngineTermination, ExplicitRepairGroup, ExplicitRepairTask, RepairLifecycleMode,
};
use poie_viability::strict_runner::run_engine_with_repair_group_native_strict;
use std::collections::BTreeMap;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(model_path), Some(target)) = (args.next(), args.next()) else {
        eprintln!("usage: iccr-user-run <model.toml> <target-resource>");
        std::process::exit(2);
    };
    let model = match Model::load(std::path::Path::new(&model_path)) {
        Ok(model) => model,
        Err(error) => {
            eprintln!("invalid model: {error}");
            std::process::exit(1);
        }
    };
    let graph = graph_from_model(&model);
    let available = available_equipment_kinds(&model);
    let steps = match plan_production_from(
        &graph,
        &BTreeMap::from([(target.clone(), 1)]),
        8,
        Some(&graph.initial_inventory),
        Some(&available),
    ) {
        Ok(steps) => steps,
        Err(error) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({"feasible": false, "error": format!("{error:?}")}))
                    .unwrap()
            );
            std::process::exit(1);
        }
    };
    if steps.is_empty() {
        // A satisfied target needs no firing; the engine rejects an empty
        // explicit repair group, so report the postcondition directly.
        let target_met = graph.initial_inventory.get(&target).copied().unwrap_or(0.0) + 1e-9 >= 1.0;
        if target_met {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "feasible": true,
                    // No engine run happens for a no-op target; do not claim executed.
                    "executed": false,
                    "already_satisfied": true,
                    "target": target,
                    "target_met": true,
                    "steps": [],
                    "termination": "AlreadySatisfied",
                    "final_inventory": graph.initial_inventory,
                    "created": 0,
                }))
                .unwrap()
            );
            return;
        }
    }
    let mut tasks = Vec::new();
    for step in &steps {
        let duration =
            graph.recipes.iter().find(|recipe| recipe.id == step.recipe).map(|recipe| recipe.duration_s).unwrap_or(1.0);
        for _ in 0..step.runs {
            let index = tasks.len();
            tasks.push(ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: step.recipe.clone(),
                duration_s: duration,
                robot_alternatives: Vec::new(),
                requires: if index == 0 { Vec::new() } else { vec![format!("t{}", index - 1)] },
                steps: Vec::new(),
            });
        }
    }
    let available_ids: Vec<String> = model
        .assets
        .values()
        .filter(|asset| {
            if asset.status != poie_ontology::model::AssetStatus::Available {
                return false;
            }
            let health = model.asset_health.get(&asset.id).map(|entry| entry.health).unwrap_or(1.0);
            let min_health = model.asset_health.get(&asset.id).map(|entry| entry.min_health).unwrap_or(0.0);
            health + 1e-9 >= min_health
        })
        .map(|asset| asset.id.clone())
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "user-pipeline".into(),
        restoration_target: available_ids.first().cloned().unwrap_or_else(|| "none".into()),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: available_ids.clone(),
        alternative_pool: available_ids,
        battery: None,
        load_kw: 0.0,
    };
    match run_engine_with_repair_group_native_strict(&model, &options, &group) {
        Ok(native) => {
            let steps: Vec<serde_json::Value> =
                steps.iter().map(|step| serde_json::json!({"recipe": step.recipe, "runs": step.runs})).collect();
            // Planning feasibility is not execution success. `executed` may be
            // true only when the canonical run completed its horizon AND the
            // requested target postcondition is actually met in final inventory.
            let completed = matches!(native.outcome.termination, EngineTermination::CompletedHorizon);
            let target_met = native.outcome.final_inventory.get(&target).copied().unwrap_or(0.0) + 1e-9 >= 1.0;
            let executed_success = completed && target_met;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "feasible": true,
                    "executed": executed_success,
                    "target": target,
                    "target_met": target_met,
                    "steps": steps,
                    "termination": format!("{:?}", native.outcome.termination),
                    "final_inventory": native.outcome.final_inventory,
                    "created": native.created_assets.len(),
                }))
                .unwrap()
            );
            if !executed_success {
                std::process::exit(1);
            }
        }
        Err(error) => {
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({"feasible": true, "executed": false, "error": format!("{error:?}")})
                )
                .unwrap()
            );
            std::process::exit(1);
        }
    }
}
