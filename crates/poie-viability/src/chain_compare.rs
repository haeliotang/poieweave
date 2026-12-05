// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cross-site audit-chain comparison. Compares two on-disk chains and reports
//! the first divergence; it does not establish consensus.

use crate::audit_chain_verify;
use crate::round_bundle;
use crate::round_journal;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainComparison {
    Same { attempts: u32, final_checkpoint_hash: String },
    Diverged { attempt: u32, reason: String },
}

pub fn compare(
    site_a: impl AsRef<Path>,
    site_b: impl AsRef<Path>,
    expected_initial_hash: &str,
) -> Result<ChainComparison, String> {
    let site_a = site_a.as_ref();
    let site_b = site_b.as_ref();
    audit_chain_verify::verify(site_a, expected_initial_hash)?;
    audit_chain_verify::verify(site_b, expected_initial_hash)?;
    let a = round_journal::load(site_a.join("journal"), Some(expected_initial_hash))?;
    let b = round_journal::load(site_b.join("journal"), Some(expected_initial_hash))?;
    let length = a.len().min(b.len());
    for index in 0..length {
        let entry_a = &a[index];
        let entry_b = &b[index];
        if entry_a.attempt != entry_b.attempt {
            return Ok(ChainComparison::Diverged { attempt: entry_a.attempt, reason: "attempt mismatch".into() });
        }
        if entry_a.authorization_id != entry_b.authorization_id {
            return Ok(ChainComparison::Diverged { attempt: entry_a.attempt, reason: "authorization mismatch".into() });
        }
        if entry_a.to_checkpoint_hash != entry_b.to_checkpoint_hash {
            return Ok(ChainComparison::Diverged {
                attempt: entry_a.attempt,
                reason: "checkpoint hash mismatch".into(),
            });
        }
    }
    if a.len() != b.len() {
        return Ok(ChainComparison::Diverged {
            attempt: (length as u32) + 1,
            reason: format!("length mismatch: {} vs {}", a.len(), b.len()),
        });
    }
    let bundles_a = round_bundle::load(site_a.join("bundle"))?;
    let bundles_b = round_bundle::load(site_b.join("bundle"))?;
    if let (Some((checkpoint_a, _)), Some((checkpoint_b, _))) = (bundles_a.last(), bundles_b.last()) {
        if checkpoint_a.state_hash != checkpoint_b.state_hash {
            return Ok(ChainComparison::Diverged {
                attempt: a.len() as u32,
                reason: "bundle state hash mismatch".into(),
            });
        }
    }
    Ok(ChainComparison::Same {
        attempts: a.len() as u32,
        final_checkpoint_hash: a.last().map(|entry| entry.to_checkpoint_hash.clone()).unwrap_or_default(),
    })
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
            "poie-compare-{name}-{}-{}",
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
    fn build(dir: &Path, rounds: usize) {
        std::fs::create_dir_all(dir).unwrap();
        let mut from = "init".to_string();
        for round in 1..=rounds {
            let cp = checkpoint(&from, round as u64);
            let to = cp.state_hash.clone();
            let entry = RoundJournalEntry {
                execution_id: "exec".into(),
                attempt: round as u32,
                authorization_id: format!("a{round}"),
                graph_hash: format!("g{round}"),
                from_checkpoint_hash: from.clone(),
                to_checkpoint_hash: to.clone(),
                survived_s: 1.0,
            };
            append(dir.join("journal"), &entry).unwrap();
            let commit = RoundCommit {
                attempt: round as u32,
                authorization_id: format!("a{round}"),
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
    fn identical_chains_compare_same() {
        let a = dir("same-a");
        let b = dir("same-b");
        build(&a, 2);
        build(&b, 2);
        assert!(matches!(compare(&a, &b, "init").unwrap(), ChainComparison::Same { attempts: 2, .. }));
        std::fs::remove_dir_all(a).ok();
        std::fs::remove_dir_all(b).ok();
    }
    #[test]
    fn missing_round_diverges() {
        let a = dir("len-a");
        let b = dir("len-b");
        build(&a, 2);
        build(&b, 1);
        assert!(matches!(compare(&a, &b, "init").unwrap(), ChainComparison::Diverged { .. }));
        std::fs::remove_dir_all(a).ok();
        std::fs::remove_dir_all(b).ok();
    }
    #[test]
    fn tampered_chain_fails_verification() {
        let a = dir("tamper-a");
        let b = dir("tamper-b");
        build(&a, 1);
        build(&b, 1);
        std::fs::write(a.join("journal").join("round-journal.jsonl"), "{}\n").unwrap();
        assert!(compare(&a, &b, "init").is_err());
        std::fs::remove_dir_all(a).ok();
        std::fs::remove_dir_all(b).ok();
    }
}
