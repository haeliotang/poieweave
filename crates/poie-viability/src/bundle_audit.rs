// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Controlled crash-point audit for the checkpoint/round bundle protocol.
//! This inspects on-disk states; it does not simulate hardware power loss.

use crate::checkpoint_full;
use crate::round_bundle;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub enum BundleState {
    Empty,
    PendingStage,
    PendingIntent,
    BundleOnly,
    Consistent,
    CheckpointOnly,
    Mismatch,
}

pub fn audit(directory: impl AsRef<Path>) -> Result<BundleState, String> {
    let directory = directory.as_ref();
    let mut stage = false;
    let mut intent = false;
    let mut bundle = false;
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".stage") {
                stage = true;
            }
            if name.ends_with(".intent") {
                intent = true;
            }
            if name.ends_with(".bundle") {
                bundle = true;
            }
        }
    }
    let checkpoint_present = directory.join("full-checkpoint.json").exists();
    if stage && !intent {
        return Ok(BundleState::PendingStage);
    }
    if intent {
        return Ok(BundleState::PendingIntent);
    }
    if !bundle && !checkpoint_present {
        return Ok(BundleState::Empty);
    }
    if bundle && !checkpoint_present {
        return Ok(BundleState::BundleOnly);
    }
    if !bundle && checkpoint_present {
        return Ok(BundleState::CheckpointOnly);
    }
    let bundles = round_bundle::load(directory)?;
    let Some((bundle_checkpoint, _)) = bundles.last() else {
        return Ok(BundleState::Empty);
    };
    let main = checkpoint_full::load(directory, None)?;
    if main.compute_state_hash() == bundle_checkpoint.compute_state_hash() {
        Ok(BundleState::Consistent)
    } else {
        Ok(BundleState::Mismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::RepairCheckpoint;
    use crate::round_bundle;
    use crate::round_commit::RoundCommit;
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-bundleaudit-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn checkpoint(at_s: f64) -> RepairCheckpoint {
        let mut cp = RepairCheckpoint {
            execution_id: "exec".into(),
            group_id: "g".into(),
            checkpoint_sequence: 1,
            at_s,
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
    fn committed(d: &Path) {
        let cp = checkpoint(1.0);
        let staged = round_bundle::stage(d, 1, &cp, &round()).unwrap();
        round_bundle::commit(&staged).unwrap();
        checkpoint_full::save(d, &cp).unwrap();
    }
    #[test]
    fn clean_commit_is_consistent() {
        let d = dir("clean");
        std::fs::create_dir_all(&d).unwrap();
        committed(&d);
        assert_eq!(audit(&d).unwrap(), BundleState::Consistent);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn stage_without_intent_is_pending() {
        let d = dir("stage");
        std::fs::create_dir_all(&d).unwrap();
        let staged = round_bundle::stage(&d, 1, &checkpoint(1.0), &round()).unwrap();
        std::fs::remove_file(d.join(format!("attempt-{}.intent", staged.attempt))).unwrap();
        assert_eq!(audit(&d).unwrap(), BundleState::PendingStage);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn bundle_without_checkpoint_is_incomplete() {
        let d = dir("bundleonly");
        std::fs::create_dir_all(&d).unwrap();
        let staged = round_bundle::stage(&d, 1, &checkpoint(1.0), &round()).unwrap();
        round_bundle::commit(&staged).unwrap();
        assert_eq!(audit(&d).unwrap(), BundleState::BundleOnly);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn differing_checkpoint_is_mismatch() {
        let d = dir("mismatch");
        std::fs::create_dir_all(&d).unwrap();
        committed(&d);
        checkpoint_full::save(&d, &checkpoint(2.0)).unwrap();
        assert_eq!(audit(&d).unwrap(), BundleState::Mismatch);
        std::fs::remove_dir_all(&d).ok();
    }
}
