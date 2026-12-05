// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single active-site marker gated by the writer lease generation. A site may
//! only claim/commit while it is the active site for the current lease owner.

use crate::writer_lease_expiry::{self, Lease};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Site {
    A,
    B,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActiveMarker {
    pub active: Site,
    pub epoch: u64,
    pub lease_token: String,
    pub lease_generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchError {
    NotOwner,
    Stale,
    Io,
}

fn marker_path(directory: &Path) -> PathBuf {
    directory.join("active-site.json")
}

pub fn read(directory: impl AsRef<Path>) -> Result<Option<ActiveMarker>, String> {
    let path = marker_path(directory.as_ref());
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map(Some).map_err(|e| e.to_string())
}

fn write(directory: &Path, marker: &ActiveMarker) -> Result<(), String> {
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = marker_path(directory);
    let tmp = directory.join("active-site.json.tmp");
    std::fs::write(&tmp, serde_json::to_string(marker).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(directory).and_then(|d| d.sync_all());
    Ok(())
}

/// Switches the active site under the current lease. A lease generation older
/// than the recorded marker is rejected so a stale owner cannot write.
pub fn activate(lease: &Lease, directory: impl AsRef<Path>, site: Site) -> Result<ActiveMarker, SwitchError> {
    if !writer_lease_expiry::still_owned(lease) {
        return Err(SwitchError::NotOwner);
    }
    let directory = directory.as_ref();
    let current = read(directory).map_err(|_| SwitchError::Io)?;
    let epoch = match &current {
        Some(marker) => {
            if marker.lease_generation > lease.generation {
                return Err(SwitchError::Stale);
            }
            marker.epoch + 1
        }
        None => 1,
    };
    let marker =
        ActiveMarker { active: site, epoch, lease_token: lease.token.clone(), lease_generation: lease.generation };
    write(directory, &marker).map_err(|_| SwitchError::Io)?;
    Ok(marker)
}

/// Returns true only when `site` is active for the lease's token and generation.
pub fn is_active(lease: &Lease, directory: impl AsRef<Path>, site: Site) -> bool {
    if !writer_lease_expiry::still_owned(lease) {
        return false;
    }
    match read(directory) {
        Ok(Some(marker)) => {
            marker.active == site && marker.lease_token == lease.token && marker.lease_generation == lease.generation
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-switch-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    #[test]
    fn activation_and_switch_increments_epoch() {
        let d = dir("switch");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w", 0, 100).unwrap();
        let a = activate(&lease, &d, Site::A).unwrap();
        assert_eq!(a.epoch, 1);
        assert!(is_active(&lease, &d, Site::A));
        assert!(!is_active(&lease, &d, Site::B));
        let b = activate(&lease, &d, Site::B).unwrap();
        assert_eq!(b.epoch, 2);
        assert!(is_active(&lease, &d, Site::B));
        assert!(!is_active(&lease, &d, Site::A));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn stale_generation_cannot_write_marker() {
        let d = dir("stale");
        std::fs::create_dir_all(&d).unwrap();
        let old = writer_lease_expiry::acquire(&d, "old", 0, 10).unwrap();
        activate(&old, &d, Site::A).unwrap();
        let new = writer_lease_expiry::acquire(&d, "new", 100, 100).unwrap();
        activate(&new, &d, Site::B).unwrap();
        assert_eq!(activate(&old, &d, Site::A), Err(SwitchError::NotOwner));
        assert!(!is_active(&old, &d, Site::A));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn no_marker_means_no_active_site() {
        let d = dir("none");
        std::fs::create_dir_all(&d).unwrap();
        let lease = writer_lease_expiry::acquire(&d, "w", 0, 100).unwrap();
        assert!(!is_active(&lease, &d, Site::A));
        assert_eq!(read(&d).unwrap(), None);
        std::fs::remove_dir_all(&d).ok();
    }
}
