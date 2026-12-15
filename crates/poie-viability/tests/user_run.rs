// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[test]
fn user_plan_json_executes_through_canonical_engine() {
    let dir = std::env::temp_dir();
    let model_path = dir.join(format!("iccr2-user-run-{}.toml", std::process::id()));
    let plan_path = dir.join(format!("iccr2-user-plan-{}.json", std::process::id()));
    std::fs::write(
        &model_path,
        r#"
schema = "poie.physical-ontology/0.3"
name = "user-run"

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
    std::fs::write(&plan_path, r#"{"feasible":true,"steps":[{"recipe":"smelt","runs":1}]}"#).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_poie-user-run"))
        .arg(&model_path)
        .arg(&plan_path)
        .output()
        .expect("run cli");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["executed"], true);
    assert_eq!(value["termination"], "CompletedHorizon");
    assert!((value["final_inventory"]["steel"].as_f64().expect("steel") - 1.0).abs() < 1e-9);
    assert_eq!(value["created"], 0);
    let _ = std::fs::remove_file(&model_path);
    let _ = std::fs::remove_file(&plan_path);
}
