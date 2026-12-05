// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Binds an exactly-once gate claim to the current writer lease token and
//! generation, so a stale lease owner cannot complete a taken-over claim.

use crate::gate_recovery;
use crate::writer_lease_expiry::{self, Lease};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseGateError {
    NotOwner,
    Io,
}

fn owner(lease: &Lease) -> String {
    format!("{}#{}", lease.token, lease.generation)
}

pub fn claim(
    lease: &Lease,
    gate_directory: impl AsRef<Path>,
    authorization_id: &str,
    attempt: u32,
    now_ms: u128,
    ttl_ms: u128,
) -> Result<bool, LeaseGateError> {
    if !writer_lease_expiry::still_owned(lease) {
        return Err(LeaseGateError::NotOwner);
    }
    gate_recovery::claim(gate_directory, authorization_id, &owner(lease), attempt, now_ms, ttl_ms)
        .map_err(|_| LeaseGateError::Io)
}

pub fn complete(
    lease: &Lease,
    gate_directory: impl AsRef<Path>,
    authorization_id: &str,
    outcome: &str,
) -> Result<(), LeaseGateError> {
    if !writer_lease_expiry::still_owned(lease) {
        return Err(LeaseGateError::NotOwner);
    }
    gate_recovery::complete(gate_directory, authorization_id, &owner(lease), outcome).map_err(|_| LeaseGateError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-leasegate-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    #[test]
    fn claim_and_complete_under_same_lease() {
        let d = dir("same");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w1", 0, 100).unwrap();
        assert!(claim(&lease, &d, "auth-1", 1, 0, 100).unwrap());
        complete(&lease, &d, "auth-1", "completed").unwrap();
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn stale_lease_owner_cannot_complete() {
        let d = dir("stale");
        std::fs::create_dir_all(&d).unwrap();
        let old = writer_lease_expiry::acquire(&d, "old", 0, 10).unwrap();
        assert!(claim(&old, &d, "auth-2", 1, 0, 10).unwrap());
        let new = writer_lease_expiry::acquire(&d, "new", 100, 100).unwrap();
        assert_eq!(complete(&old, &d, "auth-2", "completed"), Err(LeaseGateError::NotOwner));
        assert!(complete(&new, &d, "auth-2", "completed").is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn no_lease_means_no_claim() {
        let d = dir("nolease");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w1", 0, 10).unwrap();
        let _ = writer_lease_expiry::acquire(&d, "w2", 100, 100).unwrap();
        assert_eq!(claim(&lease, &d, "auth-3", 1, 0, 10), Err(LeaseGateError::NotOwner));
        std::fs::remove_dir_all(&d).ok();
    }
}
