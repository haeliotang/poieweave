// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Commits a checkpoint + round bundle only while holding the writer lease,
//! and recovers a crashed stage only for the current lease owner.

use crate::checkpoint_full;
use crate::engine::RepairCheckpoint;
use crate::round_bundle;
use crate::round_commit::RoundCommit;
use crate::writer_lease_expiry::{self, Lease};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseBundleError {
    NotOwner,
    Io,
}

pub fn commit_round(
    lease: &Lease,
    directory: impl AsRef<Path>,
    attempt: u32,
    checkpoint: &RepairCheckpoint,
    round: &RoundCommit,
) -> Result<(), LeaseBundleError> {
    if !writer_lease_expiry::still_owned(lease) {
        return Err(LeaseBundleError::NotOwner);
    }
    let directory = directory.as_ref();
    let staged = round_bundle::stage(directory, attempt, checkpoint, round).map_err(|_| LeaseBundleError::Io)?;
    round_bundle::commit(&staged).map_err(|_| LeaseBundleError::Io)?;
    checkpoint_full::save(directory, checkpoint).map_err(|_| LeaseBundleError::Io)?;
    Ok(())
}

/// Promotes a fully staged attempt only for the current lease owner.
pub fn recover(lease: &Lease, directory: impl AsRef<Path>) -> Result<usize, LeaseBundleError> {
    if !writer_lease_expiry::still_owned(lease) {
        return Err(LeaseBundleError::NotOwner);
    }
    round_bundle::recover(directory).map_err(|_| LeaseBundleError::Io)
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
            "poie-leasebundle-{name}-{}-{}",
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
    fn round() -> RoundCommit {
        RoundCommit {
            attempt: 1,
            authorization_id: "a1".into(),
            graph_hash: "g1".into(),
            from_checkpoint_hash: "a".into(),
            to_checkpoint_hash: "b".into(),
            survived_s: 1.0,
        }
    }
    #[test]
    fn commits_bundle_and_checkpoint_under_lease() {
        let d = dir("commit");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w1", 0, 100).unwrap();
        commit_round(&lease, &d, 1, &checkpoint(), &round()).unwrap();
        assert_eq!(round_bundle::load(&d).unwrap().len(), 1);
        assert!(checkpoint_full::load(&d, None).is_ok());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn stale_owner_cannot_recover_stage() {
        let d = dir("stale");
        std::fs::create_dir_all(&d).unwrap();
        let old = writer_lease_expiry::acquire(&d, "old", 0, 10).unwrap();
        let _ = round_bundle::stage(&d, 1, &checkpoint(), &round()).unwrap();
        let _new = writer_lease_expiry::acquire(&d, "new", 100, 10).unwrap();
        assert_eq!(recover(&old, &d), Err(LeaseBundleError::NotOwner));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn current_owner_recovers_stage() {
        let d = dir("owner");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "owner", 0, 100).unwrap();
        let _ = round_bundle::stage(&d, 1, &checkpoint(), &round()).unwrap();
        assert_eq!(recover(&lease, &d).unwrap(), 1);
        assert_eq!(round_bundle::load(&d).unwrap().len(), 1);
        std::fs::remove_dir_all(&d).ok();
    }
}
