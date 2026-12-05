// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn dir(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("poie-crash-{name}-{}", std::process::id()))
}

fn spawn(mode: &str, path: &std::path::Path) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_poie-p50-checkpoint-writer"))
        .arg(path)
        .arg(mode)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn wait_for(path: &std::path::Path) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if path.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn sigkill_after_atomic_save_leaves_recoverable_checkpoint() {
    let path = dir("ready");
    std::fs::create_dir_all(&path).unwrap();
    let mut child = spawn("ready", &path);
    assert!(wait_for(&path.join("full-checkpoint.json")));
    child.kill().unwrap();
    let _ = child.wait();
    let checkpoint = poie_viability::checkpoint_full::load(&path, Some("prev")).unwrap();
    assert_eq!(checkpoint.compute_state_hash(), checkpoint.state_hash);
    std::fs::remove_dir_all(&path).ok();
}

#[test]
fn sigkill_before_rename_leaves_no_loadable_checkpoint() {
    let path = dir("tmp");
    std::fs::create_dir_all(&path).unwrap();
    let mut child = spawn("tmp", &path);
    assert!(wait_for(&path.join("full-checkpoint.json.tmp")));
    child.kill().unwrap();
    let _ = child.wait();
    assert!(poie_viability::checkpoint_full::load(&path, None).is_err());
    std::fs::remove_dir_all(&path).ok();
}
