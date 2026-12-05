// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Local exactly-once execution gate keyed by authorization id. This is a
//! single-host guard, not distributed exactly-once.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GateRecord {
    pub authorization_id: String,
    pub attempt: u32,
    pub outcome: String,
}

fn path(directory: &Path, authorization_id: &str) -> PathBuf {
    let safe: String = authorization_id
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' })
        .collect();
    directory.join(format!("{safe}.gate.json"))
}

/// Claims an authorization before execution. Returns false if it was already
/// claimed by any attempt, including a crashed one.
pub fn claim(directory: impl AsRef<Path>, authorization_id: &str, attempt: u32) -> Result<bool, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = path(directory, authorization_id);
    let record = GateRecord { authorization_id: authorization_id.into(), attempt, outcome: "claimed".into() };
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(serde_json::to_string(&record).map_err(|e| e.to_string())?.as_bytes())
                .map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

/// Records a terminal outcome. Re-recording is rejected so a replay cannot
/// rewrite history.
pub fn complete(
    directory: impl AsRef<Path>,
    authorization_id: &str,
    attempt: u32,
    outcome: &str,
) -> Result<(), String> {
    let directory = directory.as_ref();
    let path = path(directory, authorization_id);
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut record: GateRecord = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if record.outcome != "claimed" {
        return Err("authorization already completed".into());
    }
    record.attempt = attempt;
    record.outcome = outcome.into();
    std::fs::write(&path, serde_json::to_string(&record).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn load(directory: impl AsRef<Path>, authorization_id: &str) -> Result<Option<GateRecord>, String> {
    let path = path(directory.as_ref(), authorization_id);
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map(Some).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-gate-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    #[test]
    fn one_claim_per_authorization() {
        let d = dir("claim");
        assert!(claim(&d, "auth-1", 1).unwrap());
        assert!(!claim(&d, "auth-1", 2).unwrap());
        assert_eq!(load(&d, "auth-1").unwrap().unwrap().attempt, 1);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn completion_is_terminal() {
        let d = dir("complete");
        claim(&d, "auth-2", 1).unwrap();
        complete(&d, "auth-2", 1, "completed").unwrap();
        assert!(complete(&d, "auth-2", 1, "failed").is_err());
        assert_eq!(load(&d, "auth-2").unwrap().unwrap().outcome, "completed");
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn distinct_authorizations_are_independent() {
        let d = dir("distinct");
        assert!(claim(&d, "auth-3", 1).unwrap());
        assert!(claim(&d, "auth-4", 2).unwrap());
        std::fs::remove_dir_all(&d).ok();
    }
}
