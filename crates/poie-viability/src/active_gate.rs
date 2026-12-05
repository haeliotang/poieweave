// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate operations restricted to the current active site. This closes the
//! decision -> activate -> claim -> execute path on a single host.

use crate::lease_gate;
use crate::switch_protocol::{self, Site};
use crate::writer_lease_expiry::Lease;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveGateError {
    NotActive,
    NotOwner,
    Rejected,
    Io,
}

#[allow(clippy::too_many_arguments)]
pub fn claim(
    lease: &Lease,
    active_directory: impl AsRef<Path>,
    gate_directory: impl AsRef<Path>,
    site: Site,
    authorization_id: &str,
    attempt: u32,
    now_ms: u128,
    ttl_ms: u128,
) -> Result<bool, ActiveGateError> {
    if !switch_protocol::is_active(lease, active_directory, site) {
        return Err(ActiveGateError::NotActive);
    }
    match lease_gate::claim(lease, gate_directory, authorization_id, attempt, now_ms, ttl_ms) {
        Ok(claimed) => Ok(claimed),
        Err(lease_gate::LeaseGateError::NotOwner) => Err(ActiveGateError::NotOwner),
        Err(_) => Err(ActiveGateError::Io),
    }
}

pub fn complete(
    lease: &Lease,
    active_directory: impl AsRef<Path>,
    gate_directory: impl AsRef<Path>,
    site: Site,
    authorization_id: &str,
    outcome: &str,
) -> Result<(), ActiveGateError> {
    if !switch_protocol::is_active(lease, active_directory, site) {
        return Err(ActiveGateError::NotActive);
    }
    match lease_gate::complete(lease, gate_directory, authorization_id, outcome) {
        Ok(()) => Ok(()),
        Err(lease_gate::LeaseGateError::NotOwner) => Err(ActiveGateError::NotOwner),
        Err(_) => Err(ActiveGateError::Rejected),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writer_lease_expiry;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-activegate-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    #[test]
    fn only_active_site_can_claim() {
        let d = dir("active");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w", 0, 100).unwrap();
        switch_protocol::activate(&lease, &d, Site::A).unwrap();
        assert_eq!(claim(&lease, &d, &d, Site::B, "auth-1", 1, 0, 100), Err(ActiveGateError::NotActive));
        assert!(claim(&lease, &d, &d, Site::A, "auth-1", 1, 0, 100).unwrap());
        complete(&lease, &d, &d, Site::A, "auth-1", "completed").unwrap();
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn switch_fences_old_site() {
        let d = dir("switch");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w", 0, 100).unwrap();
        switch_protocol::activate(&lease, &d, Site::A).unwrap();
        switch_protocol::activate(&lease, &d, Site::B).unwrap();
        assert_eq!(claim(&lease, &d, &d, Site::A, "auth-2", 1, 0, 100), Err(ActiveGateError::NotActive));
        assert!(claim(&lease, &d, &d, Site::B, "auth-2", 1, 0, 100).unwrap());
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn stale_lease_cannot_use_active_site() {
        let d = dir("stale");
        std::fs::create_dir_all(&d).unwrap();
        let old = writer_lease_expiry::acquire(&d, "old", 0, 10).unwrap();
        switch_protocol::activate(&old, &d, Site::A).unwrap();
        let _new = writer_lease_expiry::acquire(&d, "new", 100, 100).unwrap();
        assert_eq!(claim(&old, &d, &d, Site::A, "auth-3", 1, 0, 10), Err(ActiveGateError::NotActive));
        std::fs::remove_dir_all(d).ok();
    }
}
