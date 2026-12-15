// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Two-site writer lease with fail-closed partition behavior. This is a
//! safety-oriented model, not distributed consensus.

use crate::checkpoint_full::{self, FullCheckpointSnapshot};
use crate::engine::RepairCheckpoint;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SiteRecord {
    token: String,
    generation: u64,
    expires_at_ms: u128,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SiteLease {
    pub token: String,
    pub generation: u64,
    pub primary: PathBuf,
    pub secondary: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteLeaseError {
    Held,
    Unavailable,
    NotOwner,
    Io,
}

fn record_path(dir: &Path) -> PathBuf {
    dir.join("site.lease.json")
}
fn generation_path(dir: &Path) -> PathBuf {
    dir.join("site.generation")
}

fn read_record(dir: &Path) -> Option<SiteRecord> {
    std::fs::read_to_string(record_path(dir)).ok().and_then(|raw| serde_json::from_str(&raw).ok())
}

fn write_record(dir: &Path, record: &SiteRecord) -> Result<(), SiteLeaseError> {
    std::fs::create_dir_all(dir).map_err(|_| SiteLeaseError::Io)?;
    let body = serde_json::to_string(record).map_err(|_| SiteLeaseError::Io)?;
    let tmp = dir.join("site.lease.json.tmp");
    std::fs::write(&tmp, body).map_err(|_| SiteLeaseError::Io)?;
    std::fs::rename(&tmp, record_path(dir)).map_err(|_| SiteLeaseError::Io)?;
    let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
    Ok(())
}

fn prepare_site(dir: &Path, token: &str, now_ms: u128, ttl_ms: u128) -> Result<u64, SiteLeaseError> {
    if !dir.exists() {
        return Err(SiteLeaseError::Unavailable);
    }
    // Atomic acquisition guard: only one writer may inspect and update a site
    // at a time. A leftover guard older than the lease TTL is reclaimed once;
    // a fresh guard fails closed.
    let lock_path = dir.join("site.acquire.lock");
    fn create_guard(path: &Path, now_ms: u128) -> Result<(), SiteLeaseError> {
        use std::io::Write;
        let mut file =
            std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|_| SiteLeaseError::Held)?;
        let _ = write!(file, "{now_ms}");
        Ok(())
    }
    if let Err(error) = create_guard(&lock_path, now_ms) {
        let stale = std::fs::read_to_string(&lock_path)
            .ok()
            .and_then(|raw| raw.trim().parse::<u128>().ok())
            .is_some_and(|created_ms| now_ms.saturating_sub(created_ms) > ttl_ms);
        if !stale {
            return Err(error);
        }
        let _ = std::fs::remove_file(&lock_path);
        create_guard(&lock_path, now_ms)?;
    }
    let result = (|| -> Result<u64, SiteLeaseError> {
        if let Some(record) = read_record(dir) {
            if now_ms < record.expires_at_ms {
                return Err(SiteLeaseError::Held);
            }
        }
        let previous =
            std::fs::read_to_string(generation_path(dir)).ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
        let generation = previous + 1;
        std::fs::write(generation_path(dir), generation.to_string()).map_err(|_| SiteLeaseError::Io)?;
        write_record(dir, &SiteRecord { token: token.into(), generation, expires_at_ms: now_ms + ttl_ms })?;
        Ok(generation)
    })();
    let _ = std::fs::remove_file(&lock_path);
    result
}

fn owns(dir: &Path, lease: &SiteLease) -> bool {
    read_record(dir).is_some_and(|record| record.token == lease.token && record.generation == lease.generation)
}

fn clear(dir: &Path) {
    let _ = std::fs::remove_file(record_path(dir));
}

/// Prepares both sites. If either site is unavailable or held, the prepared
/// site is rolled back, so no writer may commit.
pub fn acquire(
    primary: impl AsRef<Path>,
    secondary: impl AsRef<Path>,
    token: &str,
    now_ms: u128,
    ttl_ms: u128,
) -> Result<SiteLease, SiteLeaseError> {
    let primary = primary.as_ref().to_path_buf();
    let secondary = secondary.as_ref().to_path_buf();
    let generation = prepare_site(&primary, token, now_ms, ttl_ms)?;
    match prepare_site(&secondary, token, now_ms, ttl_ms) {
        Ok(secondary_generation) => {
            Ok(SiteLease { token: token.into(), generation: generation.max(secondary_generation), primary, secondary })
        }
        Err(error) => {
            clear(&primary);
            Err(error)
        }
    }
}

pub fn release(lease: &SiteLease) {
    if owns(&lease.primary, lease) {
        clear(&lease.primary);
    }
    if owns(&lease.secondary, lease) {
        clear(&lease.secondary);
    }
}

/// Commits only when both sites still recognize the token/generation.
pub fn commit(lease: &SiteLease, checkpoint: &RepairCheckpoint) -> Result<(), SiteLeaseError> {
    if !owns(&lease.primary, lease) || !owns(&lease.secondary, lease) {
        return Err(SiteLeaseError::NotOwner);
    }
    let snapshot = FullCheckpointSnapshot::from_checkpoint(checkpoint);
    let path = lease.primary.join("full-checkpoint.json");
    let tmp = lease.primary.join("full-checkpoint.json.tmp");
    let body = format!("{}\n", serde_json::to_string_pretty(&snapshot).map_err(|_| SiteLeaseError::Io)?);
    std::fs::write(&tmp, body).map_err(|_| SiteLeaseError::Io)?;
    std::fs::rename(&tmp, &path).map_err(|_| SiteLeaseError::Io)?;
    let _ = checkpoint_full::load(&lease.primary, None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    fn dirs(name: &str) -> (PathBuf, PathBuf) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir().join(format!(
            "poie-site-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        (base.join("a"), base.join("b"))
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
    #[test]
    fn both_sites_required_for_commit() {
        let (a, b) = dirs("both");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let lease = acquire(&a, &b, "w1", 0, 100).unwrap();
        commit(&lease, &checkpoint()).unwrap();
        assert_eq!(acquire(&a, &b, "w2", 50, 100), Err(SiteLeaseError::Held));
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }
    #[test]
    fn unavailable_secondary_rolls_back_primary() {
        let (a, b) = dirs("partition");
        std::fs::create_dir_all(&a).unwrap();
        let error = acquire(&a, &b, "w1", 0, 100).unwrap_err();
        assert_eq!(error, SiteLeaseError::Unavailable);
        assert!(read_record(&a).is_none());
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }
    #[test]
    fn stale_guard_is_reclaimed_after_ttl() {
        use std::io::Write;
        let (a, b) = dirs("stale-guard");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut guard = std::fs::File::create(a.join("site.acquire.lock")).unwrap();
        write!(guard, "0").unwrap();
        drop(guard);
        let lease = acquire(&a, &b, "recover", 1000, 100).expect("stale guard reclaimed");
        commit(&lease, &checkpoint()).unwrap();
        assert!(!a.join("site.acquire.lock").exists());
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }

    #[test]
    fn fresh_guard_is_not_reclaimed() {
        use std::io::Write;
        let (a, b) = dirs("fresh-guard");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut guard = std::fs::File::create(a.join("site.acquire.lock")).unwrap();
        write!(guard, "950").unwrap();
        drop(guard);
        assert_eq!(acquire(&a, &b, "blocked", 1000, 100), Err(SiteLeaseError::Held));
        assert!(a.join("site.acquire.lock").exists());
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }

    #[test]
    fn concurrent_writers_only_one_holds_lease() {
        use std::sync::Barrier;
        let (a, b) = dirs("concurrent");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let barrier = Barrier::new(2);
        let outcomes: Vec<Result<SiteLease, SiteLeaseError>> = std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for token in ["writer-a", "writer-b"] {
                let barrier = &barrier;
                let (a, b) = (&a, &b);
                handles.push(scope.spawn(move || {
                    barrier.wait();
                    acquire(a, b, token, 0, 100)
                }));
            }
            handles.into_iter().map(|handle| handle.join().expect("thread")).collect()
        });
        let winners: Vec<&SiteLease> = outcomes.iter().filter_map(|outcome| outcome.as_ref().ok()).collect();
        assert_eq!(winners.len(), 1, "{outcomes:?}");
        assert_eq!(outcomes.iter().filter(|outcome| **outcome == Err(SiteLeaseError::Held)).count(), 1);
        let winner = winners[0];
        commit(winner, &checkpoint()).expect("winner commits");
        for loser in outcomes.iter().filter_map(|outcome| outcome.as_ref().ok()) {
            if loser.token != winner.token {
                assert_eq!(commit(loser, &checkpoint()), Err(SiteLeaseError::NotOwner));
            }
        }
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }

    #[test]
    fn old_token_is_fenced_after_takeover() {
        let (a, b) = dirs("takeover");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let old = acquire(&a, &b, "old", 0, 100).unwrap();
        let new = acquire(&a, &b, "new", 101, 100).unwrap();
        assert_eq!(commit(&old, &checkpoint()), Err(SiteLeaseError::NotOwner));
        commit(&new, &checkpoint()).unwrap();
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }
}
