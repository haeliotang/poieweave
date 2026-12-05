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

#[test]
fn concurrent_writers_leave_one_complete_checkpoint() {
    let path = dir("concurrent");
    std::fs::create_dir_all(&path).unwrap();
    let mut first = spawn("ready", &path);
    // Give the first writer a head start, then race a second writer.
    std::thread::sleep(Duration::from_millis(50));
    let mut second = Command::new(env!("CARGO_BIN_EXE_poie-p50-checkpoint-writer"))
        .arg(&path)
        .arg("ready")
        .arg("200")
        .spawn()
        .unwrap();
    assert!(wait_for(&path.join("full-checkpoint.json")));
    first.kill().unwrap();
    second.kill().unwrap();
    let _ = first.wait();
    let _ = second.wait();
    let checkpoint = poie_viability::checkpoint_full::load(&path, Some("prev")).unwrap();
    assert!(checkpoint.at_s == 100.0 || checkpoint.at_s == 200.0, "{}", checkpoint.at_s);
    assert_eq!(checkpoint.compute_state_hash(), checkpoint.state_hash);
    std::fs::remove_dir_all(&path).ok();
}

#[test]
fn repeated_reads_during_writes_never_see_partial_checkpoint() {
    let path = dir("read-loop");
    std::fs::create_dir_all(&path).unwrap();
    let mut child = spawn("ready", &path);
    assert!(wait_for(&path.join("full-checkpoint.json")));
    for _ in 0..100 {
        poie_viability::checkpoint_full::load(&path, Some("prev")).unwrap();
    }
    child.kill().unwrap();
    let _ = child.wait();
    std::fs::remove_dir_all(&path).ok();
}
