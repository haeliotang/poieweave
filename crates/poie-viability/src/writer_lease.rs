// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single-writer lease with state-hash fencing for checkpoint snapshots.

use crate::checkpoint_full::{self, FullCheckpointSnapshot};
use crate::engine::RepairCheckpoint;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Lease {
    pub token: String,
    pub directory: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseError {
    Held,
    StaleState,
    NotOwner,
    Io,
}

fn lease_path(directory: &Path) -> PathBuf {
    directory.join("writer.lease")
}

pub fn try_acquire(directory: impl AsRef<Path>, token: &str) -> Result<Lease, LeaseError> {
    let directory = directory.as_ref().to_path_buf();
    std::fs::create_dir_all(&directory).map_err(|_| LeaseError::Io)?;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(lease_path(&directory)) {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(token.as_bytes()).map_err(|_| LeaseError::Io)?;
            file.sync_all().map_err(|_| LeaseError::Io)?;
            Ok(Lease { token: token.into(), directory })
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(LeaseError::Held),
        Err(_) => Err(LeaseError::Io),
    }
}

pub fn release(lease: &Lease) -> Result<(), LeaseError> {
    let path = lease_path(&lease.directory);
    let current = std::fs::read_to_string(&path).map_err(|_| LeaseError::Io)?;
    if current != lease.token {
        return Err(LeaseError::NotOwner);
    }
    std::fs::remove_file(path).map_err(|_| LeaseError::Io)
}

fn current_state(path: &Path) -> Result<Option<String>, LeaseError> {
    match checkpoint_full::load(path, None) {
        Ok(checkpoint) => Ok(Some(checkpoint.compute_state_hash())),
        Err(_) if !path.join("full-checkpoint.json").exists() => Ok(None),
        Err(_) => Err(LeaseError::Io),
    }
}

/// Commits a checkpoint only while the lease is owned by this writer and the
/// currently persisted state hash equals `expected_state_hash`.
pub fn commit(
    lease: &Lease,
    expected_state_hash: Option<&str>,
    checkpoint: &RepairCheckpoint,
) -> Result<(), LeaseError> {
    let current_token = std::fs::read_to_string(lease_path(&lease.directory)).map_err(|_| LeaseError::NotOwner)?;
    if current_token != lease.token {
        return Err(LeaseError::NotOwner);
    }
    let current = current_state(&lease.directory)?;
    if current.as_deref() != expected_state_hash {
        return Err(LeaseError::StaleState);
    }
    let snapshot = FullCheckpointSnapshot::from_checkpoint(checkpoint);
    let path = lease.directory.join("full-checkpoint.json");
    let tmp = lease.directory.join("full-checkpoint.json.tmp");
    let body = format!("{}\n", serde_json::to_string_pretty(&snapshot).map_err(|_| LeaseError::Io)?);
    std::fs::write(&tmp, body).map_err(|_| LeaseError::Io)?;
    std::fs::rename(&tmp, &path).map_err(|_| LeaseError::Io)?;
    let _ = std::fs::File::open(&lease.directory).and_then(|dir| dir.sync_all());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-lease-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn checkpoint(seq: u64) -> RepairCheckpoint {
        let mut cp = RepairCheckpoint {
            execution_id: "exec".into(),
            group_id: "g".into(),
            checkpoint_sequence: seq,
            at_s: 100.0,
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
            remaining_horizon_s: 1000.0,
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
    #[test]
    fn fenced_commit_advances_chain() {
        let d = dir("advance");
        let first = checkpoint(1);
        let lease = try_acquire(&d, "w1").unwrap();
        commit(&lease, None, &first).unwrap();
        release(&lease).unwrap();
        let lease = try_acquire(&d, "w2").unwrap();
        let second = checkpoint(2);
        commit(&lease, Some(&first.compute_state_hash()), &second).unwrap();
        let loaded = checkpoint_full::load(&d, None).unwrap();
        assert_eq!(loaded.checkpoint_sequence, 2);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn stale_writer_cannot_overwrite_newer_state() {
        let d = dir("stale");
        let first = checkpoint(1);
        let lease = try_acquire(&d, "w1").unwrap();
        commit(&lease, None, &first).unwrap();
        release(&lease).unwrap();
        let lease = try_acquire(&d, "w2").unwrap();
        let second = checkpoint(2);
        commit(&lease, Some(&first.compute_state_hash()), &second).unwrap();
        release(&lease).unwrap();
        let lease = try_acquire(&d, "w3").unwrap();
        assert_eq!(commit(&lease, Some(&first.compute_state_hash()), &checkpoint(3)), Err(LeaseError::StaleState));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn second_lease_is_rejected_until_release() {
        let d = dir("held");
        let lease = try_acquire(&d, "w1").unwrap();
        assert_eq!(try_acquire(&d, "w2"), Err(LeaseError::Held));
        release(&lease).unwrap();
        assert!(try_acquire(&d, "w2").is_ok());
        std::fs::remove_dir_all(&d).ok();
    }
}
