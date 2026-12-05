// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cross-file transaction: a stage directory holds checkpoint + round record;
//! an intent file marks the stage ready; commit renames the stage to a bundle.

use crate::checkpoint_full::FullCheckpointSnapshot;
use crate::engine::RepairCheckpoint;
use crate::round_commit::RoundCommit;
use std::path::{Path, PathBuf};

pub struct Staged {
    pub directory: PathBuf,
    pub attempt: u32,
}

fn stage_path(directory: &Path, attempt: u32) -> PathBuf {
    directory.join(format!("attempt-{attempt}.stage"))
}
fn bundle_path(directory: &Path, attempt: u32) -> PathBuf {
    directory.join(format!("attempt-{attempt}.bundle"))
}
fn intent_path(directory: &Path, attempt: u32) -> PathBuf {
    directory.join(format!("attempt-{attempt}.intent"))
}

pub fn stage(
    directory: impl AsRef<Path>,
    attempt: u32,
    checkpoint: &RepairCheckpoint,
    round: &RoundCommit,
) -> Result<Staged, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    if stage_path(directory, attempt).exists() || bundle_path(directory, attempt).exists() {
        return Err("attempt already staged or committed".into());
    }
    let stage = stage_path(directory, attempt);
    std::fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
    let checkpoint_body =
        serde_json::to_string(&FullCheckpointSnapshot::from_checkpoint(checkpoint)).map_err(|e| e.to_string())?;
    std::fs::write(stage.join("checkpoint.json"), checkpoint_body).map_err(|e| e.to_string())?;
    let round_body = serde_json::to_string(round).map_err(|e| e.to_string())?;
    std::fs::write(stage.join("round.json"), round_body).map_err(|e| e.to_string())?;
    std::fs::write(intent_path(directory, attempt), format!("attempt={attempt}")).map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(directory).and_then(|d| d.sync_all());
    Ok(Staged { directory: directory.to_path_buf(), attempt })
}

pub fn commit(staged: &Staged) -> Result<PathBuf, String> {
    let stage = stage_path(&staged.directory, staged.attempt);
    let bundle = bundle_path(&staged.directory, staged.attempt);
    if !intent_path(&staged.directory, staged.attempt).exists() {
        return Err("no intent for staged attempt".into());
    }
    std::fs::rename(&stage, &bundle).map_err(|e| e.to_string())?;
    std::fs::remove_file(intent_path(&staged.directory, staged.attempt)).map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(&staged.directory).and_then(|d| d.sync_all());
    Ok(bundle)
}

/// Promotes a fully staged attempt when the process crashed after intent and
/// before rename. Returns the number of promoted attempts.
pub fn recover(directory: impl AsRef<Path>) -> Result<usize, String> {
    let directory = directory.as_ref();
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Ok(0);
    };
    let mut promoted = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(attempt) = name
            .strip_prefix("attempt-")
            .and_then(|rest| rest.strip_suffix(".intent"))
            .and_then(|value| value.parse::<u32>().ok())
        else {
            continue;
        };
        let stage = stage_path(directory, attempt);
        if !stage.join("checkpoint.json").exists() || !stage.join("round.json").exists() {
            return Err(format!("intent without complete stage for attempt {attempt}"));
        }
        let checkpoint_body = std::fs::read_to_string(stage.join("checkpoint.json")).map_err(|e| e.to_string())?;
        let snapshot: FullCheckpointSnapshot = serde_json::from_str(&checkpoint_body).map_err(|e| e.to_string())?;
        snapshot.to_checkpoint()?;
        let round_body = std::fs::read_to_string(stage.join("round.json")).map_err(|e| e.to_string())?;
        let _round: RoundCommit = serde_json::from_str(&round_body).map_err(|e| e.to_string())?;
        std::fs::rename(&stage, bundle_path(directory, attempt)).map_err(|e| e.to_string())?;
        std::fs::remove_file(intent_path(directory, attempt)).map_err(|e| e.to_string())?;
        promoted += 1;
    }
    Ok(promoted)
}

pub fn load(directory: impl AsRef<Path>) -> Result<Vec<(RepairCheckpoint, RoundCommit)>, String> {
    let directory = directory.as_ref();
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".stage") || name.ends_with(".intent") {
                return Err("incomplete checkpoint/round transaction".into());
            }
        }
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Ok(Vec::new());
    };
    let mut bundles = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".bundle") {
            continue;
        }
        let checkpoint_body =
            std::fs::read_to_string(entry.path().join("checkpoint.json")).map_err(|e| e.to_string())?;
        let checkpoint = serde_json::from_str::<FullCheckpointSnapshot>(&checkpoint_body)
            .map_err(|e| e.to_string())?
            .to_checkpoint()?;
        let round_body = std::fs::read_to_string(entry.path().join("round.json")).map_err(|e| e.to_string())?;
        let round = serde_json::from_str::<RoundCommit>(&round_body).map_err(|e| e.to_string())?;
        bundles.push((checkpoint, round));
    }
    bundles.sort_by_key(|(_, round)| round.attempt);
    Ok(bundles)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-bundle-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn checkpoint() -> RepairCheckpoint {
        let mut cp = RepairCheckpoint {
            execution_id: "exec".into(),
            group_id: "g".into(),
            checkpoint_sequence: 1,
            at_s: 1.0,
            asset_statuses: BTreeMap::new(),
            inventory: BTreeMap::new(),
            completed_tasks: vec![],
            unfinished_tasks: vec![],
            selected_resources: BTreeMap::new(),
            active_dependencies: vec![],
            applied_failures: vec![],
            pending_failures: vec![],
            remaining_failures: vec![],
            group_status: "interrupted".into(),
            restoration_target: "a-lathe".into(),
            event_sequence: 0,
            event_batch_sequence: 0,
            remaining_horizon_s: 100.0,
            trace_history: vec![],
            completed_plans: vec![],
            completed_planning_base: BTreeMap::new(),
            source_environment: String::new(),
            state_hash: String::new(),
            predecessor_hash: String::new(),
        };
        cp.state_hash = cp.compute_state_hash();
        cp
    }
    fn round(n: u32) -> RoundCommit {
        RoundCommit {
            attempt: n,
            authorization_id: format!("a{n}"),
            graph_hash: format!("g{n}"),
            from_checkpoint_hash: "a".into(),
            to_checkpoint_hash: "b".into(),
            survived_s: 1.0,
        }
    }
    #[test]
    fn stage_commit_load() {
        let d = dir("commit");
        let staged = stage(&d, 1, &checkpoint(), &round(1)).unwrap();
        commit(&staged).unwrap();
        assert_eq!(load(&d).unwrap().len(), 1);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn crash_after_intent_is_recovered() {
        let d = dir("recover");
        let staged = stage(&d, 1, &checkpoint(), &round(1)).unwrap();
        drop(staged);
        assert_eq!(recover(&d).unwrap(), 1);
        assert_eq!(load(&d).unwrap().len(), 1);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn crash_before_intent_fails_closed() {
        let d = dir("incomplete");
        let staged = stage(&d, 1, &checkpoint(), &round(1)).unwrap();
        std::fs::remove_file(intent_path(&d, staged.attempt)).unwrap();
        assert!(load(&d).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
