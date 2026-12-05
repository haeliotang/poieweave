// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ownership- and expiry-aware exactly-once gate. A crashed owner's claim can
//! be taken over after expiry, but completed claims are never rewritten.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnedGate {
    pub authorization_id: String,
    pub owner: String,
    pub attempt: u32,
    pub expires_at_ms: u128,
    pub outcome: String,
    pub generation: u64,
}

fn path(directory: &Path, authorization_id: &str) -> PathBuf {
    let safe: String = authorization_id
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' })
        .collect();
    directory.join(format!("{safe}.owned-gate.json"))
}

fn read(path: &Path) -> Result<Option<OwnedGate>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map(Some).map_err(|e| e.to_string())
}

fn write(path: &Path, record: &OwnedGate) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string(record).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(path.parent().unwrap()).and_then(|d| d.sync_all());
    Ok(())
}

pub fn claim(
    directory: impl AsRef<Path>,
    authorization_id: &str,
    owner: &str,
    attempt: u32,
    now_ms: u128,
    ttl_ms: u128,
) -> Result<bool, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = path(directory, authorization_id);
    match read(&path)? {
        None => {
            write(
                &path,
                &OwnedGate {
                    authorization_id: authorization_id.into(),
                    owner: owner.into(),
                    attempt,
                    expires_at_ms: now_ms + ttl_ms,
                    outcome: "claimed".into(),
                    generation: 1,
                },
            )?;
            Ok(true)
        }
        Some(record) if record.outcome != "claimed" => Ok(false),
        Some(record) if now_ms < record.expires_at_ms => Ok(false),
        Some(record) => {
            write(
                &path,
                &OwnedGate {
                    authorization_id: authorization_id.into(),
                    owner: owner.into(),
                    attempt,
                    expires_at_ms: now_ms + ttl_ms,
                    outcome: "claimed".into(),
                    generation: record.generation + 1,
                },
            )?;
            Ok(true)
        }
    }
}

pub fn complete(directory: impl AsRef<Path>, authorization_id: &str, owner: &str, outcome: &str) -> Result<(), String> {
    let directory = directory.as_ref();
    let path = path(directory, authorization_id);
    let mut record = read(&path)?.ok_or_else(|| "no gate claim".to_string())?;
    if record.owner != owner {
        return Err("not gate owner".into());
    }
    if record.outcome != "claimed" {
        return Err("gate already completed".into());
    }
    record.outcome = outcome.into();
    write(&path, &record)
}

pub fn load(directory: impl AsRef<Path>, authorization_id: &str) -> Result<Option<OwnedGate>, String> {
    read(&path(directory.as_ref(), authorization_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-gaterec-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    #[test]
    fn live_claim_blocks_second_owner() {
        let d = dir("live");
        assert!(claim(&d, "a", "w1", 1, 0, 100).unwrap());
        assert!(!claim(&d, "a", "w2", 2, 50, 100).unwrap());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn expired_claim_is_taken_over_and_fenced() {
        let d = dir("takeover");
        assert!(claim(&d, "a", "w1", 1, 0, 100).unwrap());
        assert!(claim(&d, "a", "w2", 2, 101, 100).unwrap());
        assert!(complete(&d, "a", "w1", "completed").is_err());
        complete(&d, "a", "w2", "completed").unwrap();
        let record = load(&d, "a").unwrap().unwrap();
        assert_eq!(record.generation, 2);
        assert_eq!(record.attempt, 2);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn completed_claim_is_never_rewritten() {
        let d = dir("completed");
        assert!(claim(&d, "a", "w1", 1, 0, 100).unwrap());
        complete(&d, "a", "w1", "completed").unwrap();
        assert!(!claim(&d, "a", "w2", 2, 1000, 100).unwrap());
        std::fs::remove_dir_all(&d).ok();
    }
}
