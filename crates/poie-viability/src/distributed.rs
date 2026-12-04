// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Two-site prepare/commit model for authorization replication. This is a
//! research-level file protocol, not a distributed consensus implementation.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct SiteLedger {
    directory: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reserve {
    Ready,
    AlreadyCommitted,
    Conflict,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitOutcome {
    Committed,
    Uncertain,
}

#[derive(Clone, Debug)]
pub struct Reservation {
    pub authorization_id: String,
    pub sites: [SiteLedger; 2],
}

impl SiteLedger {
    pub fn new(directory: impl AsRef<Path>) -> Self {
        Self { directory: directory.as_ref().to_path_buf() }
    }
    fn prepare_path(&self, id: &str) -> PathBuf {
        self.directory.join(format!("{id}.prepare"))
    }
    fn commit_path(&self, id: &str) -> PathBuf {
        self.directory.join(format!("{id}.committed"))
    }
    pub fn prepare(&self, id: &str) -> Reserve {
        if self.commit_path(id).exists() {
            return Reserve::AlreadyCommitted;
        }
        if !self.directory.exists() {
            return Reserve::Unavailable;
        }
        match std::fs::OpenOptions::new().write(true).create_new(true).open(self.prepare_path(id)) {
            Ok(_) => Reserve::Ready,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Reserve::Conflict,
            Err(_) => Reserve::Unavailable,
        }
    }
    pub fn abort(&self, id: &str) {
        let _ = std::fs::remove_file(self.prepare_path(id));
    }
    pub fn commit(&self, id: &str, identity: &str) -> bool {
        if self.commit_path(id).exists() {
            return true;
        }
        if !self.prepare_path(id).exists() {
            return false;
        }
        std::fs::write(self.commit_path(id), format!("COMMITTED|{identity}\n")).is_ok()
    }
    pub fn status(&self, id: &str) -> &'static str {
        if self.commit_path(id).exists() {
            "COMMITTED"
        } else if self.prepare_path(id).exists() {
            "PREPARED"
        } else {
            "UNCONSUMED"
        }
    }
}

/// Prepares the authorization on both sites. A conflict or unavailable site
/// aborts the prepared site, so no execution may start.
pub fn reserve(authorization_id: &str, first: SiteLedger, second: SiteLedger) -> (Reserve, Option<Reservation>) {
    match first.prepare(authorization_id) {
        Reserve::Ready => {}
        other => return (other, None),
    }
    match second.prepare(authorization_id) {
        Reserve::Ready => {
            (Reserve::Ready, Some(Reservation { authorization_id: authorization_id.into(), sites: [first, second] }))
        }
        other => {
            first.abort(authorization_id);
            (other, None)
        }
    }
}

/// Commits at both sites. If the second site cannot commit, the result is
/// explicitly Uncertain and the caller must not retry execution.
pub fn commit(reservation: &Reservation, identity: &str) -> CommitOutcome {
    if !reservation.sites[0].commit(&reservation.authorization_id, identity) {
        return CommitOutcome::Uncertain;
    }
    if !reservation.sites[1].commit(&reservation.authorization_id, identity) {
        return CommitOutcome::Uncertain;
    }
    CommitOutcome::Committed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs() -> (PathBuf, PathBuf) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir().join(format!(
            "poie-dist-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let a = base.join("a");
        let b = base.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        (a, b)
    }

    #[test]
    fn both_sites_prepare_then_commit_exactly_once() {
        let (a, b) = dirs();
        let (reserve_state, reservation) = reserve("auth-1", SiteLedger::new(&a), SiteLedger::new(&b));
        assert_eq!(reserve_state, Reserve::Ready);
        let reservation = reservation.unwrap();
        assert_eq!(commit(&reservation, "identity-1"), CommitOutcome::Committed);
        assert_eq!(SiteLedger::new(&a).status("auth-1"), "COMMITTED");
        assert_eq!(SiteLedger::new(&b).status("auth-1"), "COMMITTED");
        assert_eq!(reserve("auth-1", SiteLedger::new(&a), SiteLedger::new(&b)).0, Reserve::AlreadyCommitted);
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }

    #[test]
    fn unavailable_second_site_aborts_first_site() {
        let (a, _b) = dirs();
        let missing = std::env::temp_dir().join("poie-dist-missing-site");
        let (reserve_state, reservation) = reserve("auth-2", SiteLedger::new(&a), SiteLedger::new(&missing));
        assert_eq!(reserve_state, Reserve::Unavailable);
        assert!(reservation.is_none());
        assert_eq!(SiteLedger::new(&a).status("auth-2"), "UNCONSUMED");
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }

    #[test]
    fn second_site_failure_is_uncertain_not_retryable() {
        let (a, b) = dirs();
        let reservation = reserve("auth-3", SiteLedger::new(&a), SiteLedger::new(&b)).1.unwrap();
        let broken_second = SiteLedger::new(b.join("missing"));
        let reservation = Reservation {
            authorization_id: reservation.authorization_id,
            sites: [reservation.sites[0].clone(), broken_second],
        };
        assert_eq!(commit(&reservation, "identity-3"), CommitOutcome::Uncertain);
        assert_eq!(SiteLedger::new(&a).status("auth-3"), "COMMITTED");
        assert_eq!(SiteLedger::new(&b).status("auth-3"), "PREPARED");
        std::fs::remove_dir_all(a.parent().unwrap()).ok();
    }
}
