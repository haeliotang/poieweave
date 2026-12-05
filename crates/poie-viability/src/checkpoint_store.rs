// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Atomic, verifiable checkpoint state snapshots.

use crate::engine::RepairCheckpoint;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckpointSnapshot {
    pub schema: String,
    pub execution_id: String,
    pub group_id: String,
    pub at_s: f64,
    pub remaining_horizon_s: f64,
    pub inventory: std::collections::BTreeMap<String, f64>,
    pub completed_tasks: Vec<String>,
    pub unfinished_tasks: Vec<String>,
    pub state_hash: String,
    pub predecessor_hash: String,
}

impl CheckpointSnapshot {
    pub fn from_checkpoint(checkpoint: &RepairCheckpoint) -> Self {
        Self {
            schema: "poie.checkpoint-snapshot/v1".into(),
            execution_id: checkpoint.execution_id.clone(),
            group_id: checkpoint.group_id.clone(),
            at_s: checkpoint.at_s,
            remaining_horizon_s: checkpoint.remaining_horizon_s,
            inventory: checkpoint.inventory.clone(),
            completed_tasks: checkpoint.completed_tasks.clone(),
            unfinished_tasks: checkpoint.unfinished_tasks.clone(),
            state_hash: checkpoint.state_hash.clone(),
            predecessor_hash: checkpoint.predecessor_hash.clone(),
        }
    }
    pub fn content_hash(&self) -> String {
        let body = serde_json::to_string(self).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(b"poie.checkpoint-snapshot/v1\x1f");
        hasher.update(body.as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

pub fn save(directory: impl AsRef<Path>, snapshot: &CheckpointSnapshot) -> Result<PathBuf, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let path = directory.join("checkpoint.json");
    let tmp = directory.join("checkpoint.json.tmp");
    let body = format!("{}\n", serde_json::to_string_pretty(snapshot).map_err(|error| error.to_string())?);
    std::fs::write(&tmp, body).map_err(|error| error.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|error| error.to_string())?;
    let _ = std::fs::File::open(directory).and_then(|dir| dir.sync_all());
    Ok(path)
}

pub fn load(directory: impl AsRef<Path>, expected_predecessor: Option<&str>) -> Result<CheckpointSnapshot, String> {
    let path = directory.as_ref().join("checkpoint.json");
    let raw = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let snapshot: CheckpointSnapshot =
        serde_json::from_str(&raw).map_err(|error| format!("malformed checkpoint: {error}"))?;
    if snapshot.schema != "poie.checkpoint-snapshot/v1" {
        return Err("unsupported checkpoint schema".into());
    }
    if snapshot.state_hash.is_empty() {
        return Err("checkpoint missing state hash".into());
    }
    if let Some(expected) = expected_predecessor {
        if snapshot.predecessor_hash != expected {
            return Err("checkpoint predecessor mismatch".into());
        }
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-checkpoint-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn snapshot(hash: &str, predecessor: &str) -> CheckpointSnapshot {
        CheckpointSnapshot {
            schema: "poie.checkpoint-snapshot/v1".into(),
            execution_id: "exec".into(),
            group_id: "g".into(),
            at_s: 100.0,
            remaining_horizon_s: 900.0,
            inventory: Default::default(),
            completed_tasks: vec!["A".into()],
            unfinished_tasks: vec!["B".into()],
            state_hash: hash.into(),
            predecessor_hash: predecessor.into(),
        }
    }
    #[test]
    fn save_and_load_roundtrip() {
        let d = dir("roundtrip");
        save(&d, &snapshot("s1", "s0")).unwrap();
        let loaded = load(&d, Some("s0")).unwrap();
        assert_eq!(loaded.state_hash, "s1");
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn predecessor_mismatch_is_rejected() {
        let d = dir("pred");
        save(&d, &snapshot("s1", "s0")).unwrap();
        assert!(load(&d, Some("other")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn malformed_checkpoint_is_rejected() {
        let d = dir("malformed");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("checkpoint.json"), "{\"schema\":").unwrap();
        assert!(load(&d, None).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
