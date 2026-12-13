// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_viability::engine::{load_checkpoint, verify_checkpoint_file};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

#[test]
fn killed_process_checkpoint_is_durably_loadable() {
    let path = std::env::temp_dir().join(format!("iccr2-kill-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-checkpoint-child"))
        .arg(&path)
        .spawn()
        .expect("spawn child");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !path.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(path.exists(), "checkpoint was not written");
    child.kill().expect("kill child");
    let status = child.wait().expect("wait");
    assert!(!status.success(), "child was expected to be killed");
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("json");
    let state_hash = value["checkpoint"]["state_hash"].as_str().expect("state hash").to_string();
    let trusted: BTreeSet<String> = BTreeSet::from([state_hash]);
    verify_checkpoint_file(&path, &trusted).expect("durable checkpoint verifies");
    let checkpoint = load_checkpoint(&path, "kill-child", &trusted).expect("load after kill");
    assert_eq!(checkpoint.execution_id, "kill-child");
    assert!((checkpoint.at_s - 5.0).abs() < 1e-9);
    assert_eq!(checkpoint.asset_statuses.get("robot-m1"), Some(&poie_ontology::model::AssetStatus::Failed));
    assert_eq!(checkpoint.completed_tasks.len() + checkpoint.unfinished_tasks.len(), 2);
    let reloaded = load_checkpoint(&path, "kill-child", &trusted).expect("reload");
    assert_eq!(reloaded.compute_state_hash(), checkpoint.compute_state_hash());
    let _ = std::fs::remove_file(&path);
}
