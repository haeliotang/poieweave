// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Executes a cross-site recovery decision safely: requires the current writer
//! lease, never deletes evidence, and persists an auditable recovery record.

use crate::audit_chain_verify;
use crate::chain_recovery::{self, RecoveryDecision};
use crate::writer_lease_expiry::{self, Lease};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActiveSite {
    A,
    B,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecoveryRecord {
    pub decision: String,
    pub active_before: ActiveSite,
    pub active_after: ActiveSite,
    pub site_a_final: String,
    pub site_b_final: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryApplyError {
    NotOwner,
    Blocked,
    Io,
}

pub fn apply(
    site_a: impl AsRef<Path>,
    site_b: impl AsRef<Path>,
    active: ActiveSite,
    lease: &Lease,
    expected_initial_hash: &str,
    record_directory: impl AsRef<Path>,
) -> Result<RecoveryRecord, RecoveryApplyError> {
    if !writer_lease_expiry::still_owned(lease) {
        return Err(RecoveryApplyError::NotOwner);
    }
    let site_a = site_a.as_ref();
    let site_b = site_b.as_ref();
    let decision = chain_recovery::decide(site_a, site_b, expected_initial_hash).map_err(|_| RecoveryApplyError::Io)?;
    let report_a = audit_chain_verify::verify(site_a, expected_initial_hash).map_err(|_| RecoveryApplyError::Io)?;
    let report_b = audit_chain_verify::verify(site_b, expected_initial_hash).map_err(|_| RecoveryApplyError::Io)?;
    let (label, active_after) = match decision {
        RecoveryDecision::Same => ("same", active),
        RecoveryDecision::UseSiteA => ("use_site_a", ActiveSite::A),
        RecoveryDecision::UseSiteB => ("use_site_b", ActiveSite::B),
        RecoveryDecision::BlockedFork { .. } => ("blocked_fork", active),
    };
    let record = RecoveryRecord {
        decision: label.into(),
        active_before: active,
        active_after,
        site_a_final: report_a.final_checkpoint_hash,
        site_b_final: report_b.final_checkpoint_hash,
    };
    let directory = record_directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|_| RecoveryApplyError::Io)?;
    let path = directory.join("recovery-record.json");
    let tmp = directory.join("recovery-record.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&record).map_err(|_| RecoveryApplyError::Io)?)
        .map_err(|_| RecoveryApplyError::Io)?;
    std::fs::rename(&tmp, &path).map_err(|_| RecoveryApplyError::Io)?;
    if matches!(decision, RecoveryDecision::BlockedFork { .. }) {
        return Err(RecoveryApplyError::Blocked);
    }
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::RepairCheckpoint;
    use crate::round_bundle;
    use crate::round_commit::RoundCommit;
    use crate::round_journal::{append, RoundJournalEntry};
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-apply-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn checkpoint(from: &str, seq: u64) -> RepairCheckpoint {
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
            predecessor_hash: from.into(),
        };
        cp.state_hash = cp.compute_state_hash();
        cp
    }
    fn build(dir: &Path, rounds: usize, tag: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let mut from = "init".to_string();
        for round in 1..=rounds {
            let cp = checkpoint(&from, round as u64);
            let to = cp.state_hash.clone();
            let auth = format!("{tag}-a{round}");
            append(
                dir.join("journal"),
                &RoundJournalEntry {
                    execution_id: "exec".into(),
                    attempt: round as u32,
                    authorization_id: auth.clone(),
                    graph_hash: format!("g{round}"),
                    from_checkpoint_hash: from.clone(),
                    to_checkpoint_hash: to.clone(),
                    survived_s: 1.0,
                },
            )
            .unwrap();
            let commit = RoundCommit {
                attempt: round as u32,
                authorization_id: auth,
                graph_hash: format!("g{round}"),
                from_checkpoint_hash: from.clone(),
                to_checkpoint_hash: to.clone(),
                survived_s: 1.0,
            };
            let staged = round_bundle::stage(dir.join("bundle"), round as u32, &cp, &commit).unwrap();
            round_bundle::commit(&staged).unwrap();
            from = to;
        }
    }
    #[test]
    fn same_chain_keeps_active_site() {
        let d = dir("same");
        let a = d.join("a");
        let b = d.join("b");
        build(&a, 1, "x");
        build(&b, 1, "x");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w", 0, 100).unwrap();
        let record = apply(&a, &b, ActiveSite::A, &lease, "init", d.join("records")).unwrap();
        assert_eq!(record.decision, "same");
        assert_eq!(record.active_after, ActiveSite::A);
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn prefix_extension_switches_to_longer() {
        let d = dir("prefix");
        let a = d.join("a");
        let b = d.join("b");
        build(&a, 2, "x");
        build(&b, 1, "x");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w", 0, 100).unwrap();
        let record = apply(&a, &b, ActiveSite::B, &lease, "init", d.join("records")).unwrap();
        assert_eq!(record.decision, "use_site_a");
        assert_eq!(record.active_after, ActiveSite::A);
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn fork_blocks_and_preserves_active_site() {
        let d = dir("fork");
        let a = d.join("a");
        let b = d.join("b");
        build(&a, 1, "left");
        build(&b, 1, "right");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w", 0, 100).unwrap();
        assert_eq!(apply(&a, &b, ActiveSite::B, &lease, "init", d.join("records")), Err(RecoveryApplyError::Blocked));
        let raw = std::fs::read_to_string(d.join("records").join("recovery-record.json")).unwrap();
        assert!(raw.contains("blocked_fork"));
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn stale_lease_cannot_apply_recovery() {
        let d = dir("stale");
        let a = d.join("a");
        let b = d.join("b");
        build(&a, 1, "x");
        build(&b, 1, "x");
        std::fs::create_dir_all(&d).unwrap();
        let old = writer_lease_expiry::acquire(&d, "old", 0, 10).unwrap();
        let _new = writer_lease_expiry::acquire(&d, "new", 100, 100).unwrap();
        assert_eq!(apply(&a, &b, ActiveSite::A, &old, "init", d.join("records")), Err(RecoveryApplyError::NotOwner));
        std::fs::remove_dir_all(d).ok();
    }
}
