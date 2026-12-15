// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
#[test]
fn creation_dense_256_completes_with_all_assets_created() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_poie-native-scale-extra"))
        .env("POIE_CREATION_NODES", "256")
        .output()
        .expect("run scale binary");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let point =
        value["creation"].as_array().expect("creation").iter().find(|point| point["size"] == 256).expect("256 point");
    assert_eq!(point["completed"], true);
    assert_eq!(point["created"], 256);
    assert!(point["elapsed_ms"].as_f64().expect("elapsed") > 0.0);
}

#[test]
fn creation_dense_1024_completes_with_all_assets_created() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_poie-native-scale-extra"))
        .env("POIE_CREATION_NODES", "1024")
        .output()
        .expect("run scale binary");
    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let point =
        value["creation"].as_array().expect("creation").iter().find(|point| point["size"] == 1024).expect("1024 point");
    assert_eq!(point["completed"], true);
    assert_eq!(point["created"], 1024);
    assert!(point["elapsed_ms"].as_f64().expect("elapsed") > 0.0);
}
