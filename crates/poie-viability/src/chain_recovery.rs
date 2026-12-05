// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cross-site recovery decision for diverged audit chains. Prefers a strict
//! prefix-extension; never resolves a fork or rewrites evidence.

use crate::audit_chain_verify;
use crate::round_journal;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryDecision {
    Same,
    UseSiteA,
    UseSiteB,
    BlockedFork { attempt: u32 },
}

pub fn decide(
    site_a: impl AsRef<Path>,
    site_b: impl AsRef<Path>,
    expected_initial_hash: &str,
) -> Result<RecoveryDecision, String> {
    let site_a = site_a.as_ref();
    let site_b = site_b.as_ref();
    audit_chain_verify::verify(site_a, expected_initial_hash)?;
    audit_chain_verify::verify(site_b, expected_initial_hash)?;
    let a = round_journal::load(site_a.join("journal"), Some(expected_initial_hash))?;
    let b = round_journal::load(site_b.join("journal"), Some(expected_initial_hash))?;
    if a.len() == b.len() {
        let same = a.iter().zip(b.iter()).all(|(left, right)| {
            left.authorization_id == right.authorization_id && left.to_checkpoint_hash == right.to_checkpoint_hash
        });
        return Ok(if same { RecoveryDecision::Same } else { RecoveryDecision::BlockedFork { attempt: 1 } });
    }
    let (longer, shorter, longer_is_a) = if a.len() > b.len() { (&a, &b, true) } else { (&b, &a, false) };
    for (index, entry) in shorter.iter().enumerate() {
        if entry.authorization_id != longer[index].authorization_id
            || entry.to_checkpoint_hash != longer[index].to_checkpoint_hash
        {
            return Ok(RecoveryDecision::BlockedFork { attempt: (index as u32) + 1 });
        }
    }
    Ok(if longer_is_a { RecoveryDecision::UseSiteA } else { RecoveryDecision::UseSiteB })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::RepairCheckpoint;
    use crate::round_bundle;
    use crate::round_commit::RoundCommit;
    use crate::round_journal::{append, RoundJournalEntry};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-recover-{name}-{}-{}",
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
    fn same_chain_is_same() {
        let a = dir("same-a");
        let b = dir("same-b");
        build(&a, 2, "x");
        build(&b, 2, "x");
        assert_eq!(decide(&a, &b, "init").unwrap(), RecoveryDecision::Same);
        std::fs::remove_dir_all(a).ok();
        std::fs::remove_dir_all(b).ok();
    }
    #[test]
    fn prefix_extension_prefers_longer_chain() {
        let a = dir("ext-a");
        let b = dir("ext-b");
        build(&a, 2, "x");
        build(&b, 1, "x");
        assert_eq!(decide(&a, &b, "init").unwrap(), RecoveryDecision::UseSiteA);
        assert_eq!(decide(&b, &a, "init").unwrap(), RecoveryDecision::UseSiteB);
        std::fs::remove_dir_all(a).ok();
        std::fs::remove_dir_all(b).ok();
    }
    #[test]
    fn same_length_fork_blocks() {
        let a = dir("fork-a");
        let b = dir("fork-b");
        build(&a, 1, "left");
        build(&b, 1, "right");
        assert!(matches!(decide(&a, &b, "init").unwrap(), RecoveryDecision::BlockedFork { .. }));
        std::fs::remove_dir_all(a).ok();
        std::fs::remove_dir_all(b).ok();
    }
}
