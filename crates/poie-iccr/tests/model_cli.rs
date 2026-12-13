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
