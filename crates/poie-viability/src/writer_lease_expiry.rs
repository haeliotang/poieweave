// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lease expiry and takeover with token fencing. A crashed writer's lease can
//! be taken over after expiry, and the old token is fenced from committing.

use crate::checkpoint_full::{self, FullCheckpointSnapshot};
use crate::engine::RepairCheckpoint;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LeaseRecord {
    pub token: String,
    pub expires_at_ms: u128,
    pub generation: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lease {
    pub token: String,
    pub generation: u64,
    pub directory: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseError {
    Held,
    NotOwner,
    StaleState,
    Io,
}

fn lease_path(directory: &Path) -> PathBuf {
    directory.join("writer.lease.json")
}

fn read_record(directory: &Path) -> Result<Option<LeaseRecord>, LeaseError> {
    let path = lease_path(directory);
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path).map_err(|_| LeaseError::Io)?;
    serde_json::from_str(&raw).map(Some).map_err(|_| LeaseError::Io)
}

fn write_record(directory: &Path, record: &LeaseRecord) -> Result<(), LeaseError> {
    let path = lease_path(directory);
    let tmp = directory.join("writer.lease.json.tmp");
    let body = serde_json::to_string(record).map_err(|_| LeaseError::Io)?;
    std::fs::write(&tmp, body).map_err(|_| LeaseError::Io)?;
    std::fs::rename(&tmp, &path).map_err(|_| LeaseError::Io)?;
    let _ = std::fs::File::open(directory).and_then(|dir| dir.sync_all());
    Ok(())
}

/// Acquires a lease if free or expired. A takeover increments the generation
/// and invalidates the previous token.
pub fn acquire(directory: impl AsRef<Path>, token: &str, now_ms: u128, ttl_ms: u128) -> Result<Lease, LeaseError> {
    let directory = directory.as_ref().to_path_buf();
    std::fs::create_dir_all(&directory).map_err(|_| LeaseError::Io)?;
    let current = read_record(&directory)?;
    match &current {
        None => {}
        Some(record) if now_ms >= record.expires_at_ms => {}
        Some(_) => return Err(LeaseError::Held),
    }
    let generation_path = directory.join("writer.generation");
    let previous =
        std::fs::read_to_string(&generation_path).ok().and_then(|value| value.trim().parse::<u64>().ok()).unwrap_or(0);
    let generation = previous + 1;
    std::fs::write(&generation_path, generation.to_string()).map_err(|_| LeaseError::Io)?;
    write_record(&directory, &LeaseRecord { token: token.into(), expires_at_ms: now_ms + ttl_ms, generation })?;
    Ok(Lease { token: token.into(), generation, directory })
}

pub fn still_owned(lease: &Lease) -> bool {
    owns(lease).is_ok()
}

fn owns(lease: &Lease) -> Result<(), LeaseError> {
    match read_record(&lease.directory)? {
        Some(record) if record.token == lease.token && record.generation == lease.generation => Ok(()),
        _ => Err(LeaseError::NotOwner),
    }
}

pub fn release(lease: &Lease) -> Result<(), LeaseError> {
    owns(lease)?;
    std::fs::remove_file(lease_path(&lease.directory)).map_err(|_| LeaseError::Io)
}

pub fn commit(
    lease: &Lease,
    expected_state_hash: Option<&str>,
    checkpoint: &RepairCheckpoint,
) -> Result<(), LeaseError> {
    owns(lease)?;
    let current = match checkpoint_full::load(&lease.directory, None) {
        Ok(existing) => Some(existing.compute_state_hash()),
        Err(_) if !lease.directory.join("full-checkpoint.json").exists() => None,
        Err(_) => return Err(LeaseError::Io),
    };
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
            "poie-leaseexp-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn checkpoint(seq: u64) -> RepairCheckpoint {
        let mut cp = RepairCheckpoint {
            execution_id: "exec".into(),
            group_id: "g".into(),
            checkpoint_sequence: seq,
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
    #[test]
    fn expired_lease_can_be_taken_over_and_old_writer_is_fenced() {
        let d = dir("takeover");
        let old = acquire(&d, "old", 0, 100).unwrap();
        let new = acquire(&d, "new", 101, 100).unwrap();
        assert_eq!(new.generation, 2);
        assert_eq!(commit(&old, None, &checkpoint(1)), Err(LeaseError::NotOwner));
        commit(&new, None, &checkpoint(1)).unwrap();
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn live_lease_blocks_second_writer() {
        let d = dir("live");
        let _first = acquire(&d, "a", 0, 100).unwrap();
        assert_eq!(acquire(&d, "b", 50, 100), Err(LeaseError::Held));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn takeover_generation_increments() {
        let d = dir("generation");
        let first = acquire(&d, "a", 0, 10).unwrap();
        release(&first).unwrap();
        let second = acquire(&d, "b", 5, 10).unwrap();
        assert_eq!(second.generation, 2);
        std::fs::remove_dir_all(&d).ok();
    }
}
