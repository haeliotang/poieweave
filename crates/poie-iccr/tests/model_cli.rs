// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use std::path::Path;

#[test]
fn user_model_cli_validates_and_summarizes_model() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-01/model.toml");
    let output =
        std::process::Command::new(env!("CARGO_BIN_EXE_iccr-model-check")).arg(&path).output().expect("run cli");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["schema"], "poie.physical-ontology/0.3");
    assert!(value["name"].as_str().is_some_and(|name| !name.is_empty()));
    assert!(value["resources"].as_u64().is_some_and(|count| count > 0));
    assert!(value["processes"].as_u64().is_some_and(|count| count > 0));
    assert_eq!(value["native_semantics"], false);
    assert_eq!(value["capability_authorizations"], 0);
}

#[test]
fn user_model_cli_rejects_missing_file() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-model-check"))
        .arg("/nonexistent/iccr2-model.toml")
        .output()
        .expect("run cli");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn user_model_cli_plans_a_target() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("iccr2-plan-{}.toml", std::process::id()));
    std::fs::write(
        &path,
        r#"
schema = "poie.physical-ontology/0.3"
name = "user-plan"

[[resource]]
id = "ore"
unit = "item"

[[resource]]
id = "steel"
unit = "item"

[[asset]]
id = "machine-1"
kind = "machine"
status = "available"
provides = ["make"]

[[lot]]
id = "lot0"
resource = "ore"
quantity = "2 item"
quality = "accepted"

[[process]]
id = "smelt"
inputs = [{ resource = "ore", quantity = "1 item" }]
outputs = [{ resource = "steel", quantity = "1 item" }]
requires_capabilities = ["make"]
duration = "10 s"
verification = "demonstrated"
"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-plan-check"))
        .arg(&path)
        .arg("steel")
        .output()
        .expect("run cli");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["feasible"], true);
    assert_eq!(value["planning_only"], true);
    assert_eq!(value["execution_verified"], false);
    assert_eq!(value["steps"][0]["recipe"], "smelt");
    let missing = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-plan-check"))
        .arg(&path)
        .arg("unobtainium")
        .output()
        .expect("run cli");
    assert_eq!(missing.status.code(), Some(1));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn user_model_end_to_end_planning_and_execution() {
    use poie_iccr::model_graph::{available_equipment_kinds, graph_from_model};
    use poie_iccr::production_plan::plan_production_from;
    use poie_viability::engine::{
        run_engine_with_repair_group_native, EngineOptions, EngineTermination, ExplicitRepairGroup, ExplicitRepairTask,
        RepairLifecycleMode,
    };
    use std::collections::BTreeMap;

    let dir = std::env::temp_dir();
    let path = dir.join(format!("iccr2-e2e-{}.toml", std::process::id()));
    std::fs::write(
        &path,
        r#"
schema = "poie.physical-ontology/0.3"
name = "user-e2e"

[[resource]]
id = "ore"
unit = "item"

[[resource]]
id = "steel"
unit = "item"

[[asset]]
id = "machine-1"
kind = "machine"
status = "available"
provides = ["make"]

[[lot]]
id = "lot0"
resource = "ore"
quantity = "2 item"
quality = "accepted"

[[process]]
id = "smelt"
inputs = [{ resource = "ore", quantity = "1 item" }]
outputs = [{ resource = "steel", quantity = "1 item" }]
requires_capabilities = ["make"]
duration = "10 s"
verification = "demonstrated"
"#,
    )
    .unwrap();
    let model = poie_ontology::model::Model::load(&path).expect("model");
    let _ = std::fs::remove_file(&path);
    let graph = graph_from_model(&model);
    let steps = plan_production_from(
        &graph,
        &BTreeMap::from([("steel".to_string(), 1)]),
        8,
        Some(&graph.initial_inventory),
        Some(&available_equipment_kinds(&model)),
    )
    .expect("plan");
    let mut tasks = Vec::new();
    for step in &steps {
        for _ in 0..step.runs {
            let index = tasks.len();
            tasks.push(ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: step.recipe.clone(),
                duration_s: 10.0,
                robot_alternatives: Vec::new(),
                requires: if index == 0 { Vec::new() } else { vec![format!("t{}", index - 1)] },
                steps: Vec::new(),
            });
        }
    }
    let group = ExplicitRepairGroup {
        group_id: "user-e2e".into(),
        restoration_target: "none".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["machine-1".into()],
        alternative_pool: vec!["machine-1".into()],
        battery: None,
        load_kw: 0.0,
    };
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
    assert!(matches!(native.outcome.termination, EngineTermination::CompletedHorizon));
    let steel = native.outcome.final_inventory.get("steel").copied().unwrap_or(0.0);
    assert!((steel - 1.0).abs() < 1e-9, "{steel}");
    assert!(native.created_assets.is_empty());
}

#[test]
fn single_command_user_runner_plans_and_executes() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("iccr2-single-{}.toml", std::process::id()));
    std::fs::write(
        &path,
        r#"
schema = "poie.physical-ontology/0.3"
name = "single-command"

[[resource]]
id = "ore"
unit = "item"

[[resource]]
id = "steel"
unit = "item"

[[asset]]
id = "machine-1"
kind = "machine"
status = "available"
provides = ["make"]

[[lot]]
id = "lot0"
resource = "ore"
quantity = "2 item"
quality = "accepted"

[[process]]
id = "smelt"
inputs = [{ resource = "ore", quantity = "1 item" }]
outputs = [{ resource = "steel", quantity = "1 item" }]
requires_capabilities = ["make"]
duration = "10 s"
verification = "demonstrated"
"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-user-run"))
        .arg(&path)
        .arg("steel")
        .output()
        .expect("run cli");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["feasible"], true);
    assert_eq!(value["executed"], true);
    assert_eq!(value["termination"], "CompletedHorizon");
    assert_eq!(value["steps"][0]["recipe"], "smelt");
    assert!((value["final_inventory"]["steel"].as_f64().expect("steel") - 1.0).abs() < 1e-9);

    let missing = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-user-run"))
        .arg(&path)
        .arg("unobtainium")
        .output()
        .expect("run cli");
    assert_eq!(missing.status.code(), Some(1));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn single_command_user_runner_rejects_blocked_execution() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("iccr3-wear-{}.toml", std::process::id()));
    std::fs::write(
        &path,
        r#"
schema = "poie.physical-ontology/0.3"
name = "wear-blocked"
native_semantics = true

[[resource]]
id = "ore"
unit = "item"

[[resource]]
id = "steel"
unit = "item"

[[resource]]
id = "part"
unit = "item"

[[asset]]
id = "machine-1"
kind = "machine"
status = "available"
provides = ["make"]

[[asset_health]]
id = "machine-1"
health = 1.0
min_health = 0.2

[[lot]]
id = "lot0"
resource = "ore"
quantity = "8 item"
quality = "accepted"

[[process]]
id = "grind"
inputs = [{ resource = "ore", quantity = "1 item" }]
outputs = [{ resource = "steel", quantity = "1 item" }]
requires_capabilities = ["make"]
duration = "10 s"
verification = "demonstrated"

[[process]]
id = "assemble"
inputs = [{ resource = "steel", quantity = "3 item" }]
outputs = [{ resource = "part", quantity = "1 item" }]
duration = "10 s"
verification = "demonstrated"

[[process_wear]]
process = "grind"
per_use = 0.5
"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-user-run"))
        .arg(&path)
        .arg("part")
        .output()
        .expect("run cli");
    assert_eq!(output.status.code(), Some(1), "blocked execution must not exit 0");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["feasible"], true);
    assert_eq!(value["executed"], false);
    assert_eq!(value["target_met"], false);
    assert!(value["termination"].as_str().is_some_and(|text| text.contains("Blocked")), "{value}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn single_command_user_runner_rejects_non_integer_planner_quantity() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("iccr3-shortfall-{}.toml", std::process::id()));
    std::fs::write(
        &path,
        r#"
schema = "poie.physical-ontology/0.3"
name = "fractional-shortfall"

[[resource]]
id = "ore"
unit = "item"

[[resource]]
id = "steel"
unit = "item"

[[asset]]
id = "machine-1"
kind = "machine"
status = "available"
provides = ["make"]

[[lot]]
id = "lot0"
resource = "ore"
quantity = "1 item"
quality = "accepted"

[[process]]
id = "smelt"
inputs = [{ resource = "ore", quantity = "1 item" }]
outputs = [{ resource = "steel", quantity = "0.6 item" }]
requires_capabilities = ["make"]
duration = "10 s"
verification = "demonstrated"
"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-user-run"))
        .arg(&path)
        .arg("steel")
        .output()
        .expect("run cli");
    assert_eq!(output.status.code(), Some(1), "non-integer plan must fail closed, not fake success");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["feasible"], false);
    assert!(value["error"].as_str().is_some_and(|error| error.contains("UnsupportedAmount")), "{value}");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn single_command_user_runner_accepts_already_satisfied_target() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("iccr3-already-{}.toml", std::process::id()));
    std::fs::write(
        &path,
        r#"
schema = "poie.physical-ontology/0.3"
name = "already-satisfied"

[[resource]]
id = "steel"
unit = "item"

[[lot]]
id = "lot0"
resource = "steel"
quantity = "1 item"
quality = "accepted"
"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-user-run"))
        .arg(&path)
        .arg("steel")
        .output()
        .expect("run cli");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["feasible"], true);
    // No-op targets do not claim engine execution.
    assert_eq!(value["executed"], false);
    assert_eq!(value["already_satisfied"], true);
    assert_eq!(value["target_met"], true);
    assert_eq!(value["termination"], "AlreadySatisfied");
    assert_eq!(value["steps"].as_array().map(Vec::len), Some(0));
    let _ = std::fs::remove_file(&path);
}
