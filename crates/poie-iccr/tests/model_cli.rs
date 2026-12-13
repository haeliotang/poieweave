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
    assert_eq!(value["steps"][0]["recipe"], "smelt");
    let missing = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-plan-check"))
        .arg(&path)
        .arg("unobtainium")
        .output()
        .expect("run cli");
    assert_eq!(missing.status.code(), Some(1));
    let _ = std::fs::remove_file(&path);
}
