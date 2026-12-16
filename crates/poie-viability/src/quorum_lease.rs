// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 6 slice: quorum-based writer fence model. Two writers can never both
//! obtain a lease when every granted quorum intersects on at least one site,
//! because the shared site holds the first writer's unexpired record. This is
//! a safety model for the split-brain boundary, not a consensus protocol.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteRecord {
    pub token: String,
    pub generation: u64,
    pub expires_at_ms: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuorumError {
    NoQuorum,
    Held,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuorumLease {
    pub token: String,
    pub generation: u64,
    pub sites: Vec<usize>,
    pub expires_at_ms: u128,
}

impl QuorumLease {
    pub fn is_valid_at(&self, records: &[Option<SiteRecord>], now_ms: u128) -> bool {
        now_ms < self.expires_at_ms
            && self.sites.iter().all(|site| {
                records
                    .get(*site)
                    .and_then(|record| record.as_ref())
                    .is_some_and(|record| record.token == self.token && record.generation == self.generation)
            })
    }
}

/// Attempts to acquire a writer lease on a majority quorum of reachable sites.
/// `reachable` marks sites currently visible to this writer; `records` holds the
/// last known lease record per site.
pub fn acquire_quorum(
    reachable: &[bool],
    records: &mut [Option<SiteRecord>],
    token: &str,
    now_ms: u128,
    ttl_ms: u128,
) -> Result<QuorumLease, QuorumError> {
    let site_count = reachable.len();
    if site_count == 0 || records.len() != site_count {
        return Err(QuorumError::NoQuorum);
    }
    let quorum = site_count / 2 + 1;
    let candidates: Vec<usize> = (0..site_count).filter(|site| reachable[*site]).collect();
    if candidates.len() < quorum {
        return Err(QuorumError::NoQuorum);
    }
    // Every selected site must be free; select the first quorum of free sites.
    let free: Vec<usize> = candidates
        .iter()
        .copied()
        .filter(|site| match &records[*site] {
            Some(record) => now_ms >= record.expires_at_ms,
            None => true,
        })
        .collect();
    if free.len() < quorum {
        return Err(QuorumError::Held);
    }
    let selected: Vec<usize> = free.into_iter().take(quorum).collect();
    let mut generation = 0u64;
    for site in &selected {
        generation = generation.max(records[*site].as_ref().map(|record| record.generation).unwrap_or(0)) + 1;
    }
    for site in &selected {
        records[*site] = Some(SiteRecord { token: token.to_string(), generation, expires_at_ms: now_ms + ttl_ms });
    }
    Ok(QuorumLease { token: token.to_string(), generation, sites: selected, expires_at_ms: now_ms + ttl_ms })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records(count: usize) -> Vec<Option<SiteRecord>> {
        vec![None; count]
    }

    #[test]
    fn majority_quorum_grants_and_minority_partition_rejects() {
        let mut sites = records(3);
        let lease = acquire_quorum(&[true, true, false], &mut sites, "writer-a", 0, 100).expect("quorum");
        assert_eq!(lease.sites.len(), 2);
        assert!(acquire_quorum(&[false, false, true], &mut sites, "writer-b", 10, 100).is_err());
    }

    #[test]
    fn overlapping_quorum_is_fenced_by_shared_site() {
        let mut sites = records(5);
        let first = acquire_quorum(&[true, true, true, false, false], &mut sites, "writer-a", 0, 100).expect("first");
        assert_eq!(first.sites.len(), 3);
        // A second writer sees a different majority (sites 2,3,4); site 2 is
        // shared with the first quorum and still holds an unexpired record.
        let second = acquire_quorum(&[false, false, true, true, true], &mut sites, "writer-b", 10, 100);
        assert_eq!(second, Err(QuorumError::Held));
        assert!(first.is_valid_at(&sites, 10));
    }

    #[test]
    fn expired_lease_allows_takeover_and_old_lease_cannot_commit() {
        let mut sites = records(3);
        let old = acquire_quorum(&[true, true, true], &mut sites, "old", 0, 100).expect("old");
        assert!(old.is_valid_at(&sites, 50));
        let new = acquire_quorum(&[true, true, true], &mut sites, "new", 101, 100).expect("takeover");
        assert!(new.is_valid_at(&sites, 101));
        assert!(!old.is_valid_at(&sites, 101));
    }
}
