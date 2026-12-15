// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8: execute a plan JSON produced by `iccr-plan-check` for a
//! user-authored canonical model through the canonical engine.
use poie_ontology::model::{AssetStatus, Model};
use poie_viability::engine::{
    run_engine_with_repair_group_native, EngineOptions, ExplicitRepairGroup, ExplicitRepairTask, RepairLifecycleMode,
};
use std::collections::BTreeMap;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(model_path), Some(plan_path)) = (args.next(), args.next()) else {
        eprintln!("usage: poie-user-run <model.toml> <plan.json>");
        std::process::exit(2);
    };
    let model = match Model::load(std::path::Path::new(&model_path)) {
        Ok(model) => model,
        Err(error) => {
            eprintln!("invalid model: {error}");
            std::process::exit(1);
        }
    };
    let plan: serde_json::Value = match std::fs::read_to_string(&plan_path)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))
    {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("invalid plan: {error}");
            std::process::exit(1);
        }
    };
    if plan["feasible"] != true {
        eprintln!("plan is not feasible: {plan}");
        std::process::exit(1);
    }
    let mut tasks = Vec::new();
    if let Some(steps) = plan["steps"].as_array() {
        for step in steps {
            let recipe = step["recipe"].as_str().unwrap_or_default().to_string();
            let runs = step["runs"].as_u64().unwrap_or(0);
            let duration = model
                .processes
                .iter()
                .find(|process| process.id == recipe)
                .and_then(|process| process.duration_s)
                .unwrap_or(10.0);
            for _ in 0..runs {
                let index = tasks.len();
                tasks.push(ExplicitRepairTask {
                    task_id: format!("t{index}"),
                    process: recipe.clone(),
                    duration_s: duration,
                    robot_alternatives: Vec::new(),
                    requires: if index == 0 { Vec::new() } else { vec![format!("t{}", index - 1)] },
                    steps: Vec::new(),
                });
            }
        }
    }
    let available: Vec<String> = model
        .assets
        .values()
        .filter(|asset| asset.status == AssetStatus::Available)
        .map(|asset| asset.id.clone())
        .collect();
    let restoration_target = available.first().cloned().unwrap_or_else(|| "none".into());
    let group = ExplicitRepairGroup {
        group_id: "user-run".into(),
        restoration_target,
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: available.clone(),
        alternative_pool: available,
        battery: None,
        load_kw: 0.0,
    };
    match run_engine_with_repair_group_native(&model, &options, &group) {
        Ok(native) => {
            let inventory: BTreeMap<String, f64> = native.outcome.final_inventory.clone();
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "executed": true,
                    "termination": format!("{:?}", native.outcome.termination),
                    "final_inventory": inventory,
                    "created": native.created_assets.len(),
                }))
                .unwrap()
            );
        }
        Err(error) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({"executed": false, "error": format!("{error:?}")}))
                    .unwrap()
            );
            std::process::exit(1);
        }
    }
}
