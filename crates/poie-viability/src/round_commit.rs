// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single atomic attempt+journal record. A crash mid-write leaves a malformed
//! record and the attempt consumed; loading fails closed.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundCommit {
    pub attempt: u32,
    pub authorization_id: String,
    pub graph_hash: String,
    pub from_checkpoint_hash: String,
    pub to_checkpoint_hash: String,
    pub survived_s: f64,
}

/// Atomically consumes one attempt slot and writes its journal record in the
/// same file. The attempt number is the slot; `create_new` makes it one-shot.
pub fn commit(directory: impl AsRef<Path>, record: &RoundCommit) -> Result<PathBuf, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join(format!("{}.round.commit", record.attempt));
    let body = serde_json::to_string(record).map_err(|e| e.to_string())?;
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            let _ = std::fs::File::open(directory).and_then(|d| d.sync_all());
            Ok(path)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err("attempt already committed".into()),
        Err(error) => Err(error.to_string()),
    }
}

pub fn load(directory: impl AsRef<Path>, expected_initial: Option<&str>) -> Result<Vec<RoundCommit>, String> {
    let directory = directory.as_ref();
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Ok(Vec::new());
    };
    let mut records = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".round.commit") {
            continue;
        }
        let raw = std::fs::read_to_string(entry.path()).map_err(|e| e.to_string())?;
        records.push(
            serde_json::from_str::<RoundCommit>(&raw).map_err(|e| format!("malformed or torn round commit: {e}"))?,
        );
    }
    records.sort_by_key(|record| record.attempt);
    for (index, record) in records.iter().enumerate() {
        if record.attempt as usize != index + 1 {
            return Err(format!("round commit order broken at {}", record.attempt));
        }
        if index == 0 {
            if let Some(expected) = expected_initial {
                if record.from_checkpoint_hash != expected {
                    return Err("round commit initial checkpoint mismatch".into());
                }
            }
        } else if records[index - 1].to_checkpoint_hash != record.from_checkpoint_hash {
            return Err(format!("round commit lineage mismatch at {}", record.attempt));
        }
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-roundcommit-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn record(n: u32, from: &str, to: &str) -> RoundCommit {
        RoundCommit {
            attempt: n,
            authorization_id: format!("a{n}"),
            graph_hash: format!("g{n}"),
            from_checkpoint_hash: from.into(),
            to_checkpoint_hash: to.into(),
            survived_s: 1.0,
        }
    }
    #[test]
    fn commit_and_load_chain() {
        let d = dir("chain");
        commit(&d, &record(1, "a", "b")).unwrap();
        commit(&d, &record(2, "b", "c")).unwrap();
        assert_eq!(load(&d, Some("a")).unwrap().len(), 2);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn duplicate_attempt_is_rejected() {
        let d = dir("duplicate");
        commit(&d, &record(1, "a", "b")).unwrap();
        assert!(commit(&d, &record(1, "b", "c")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn torn_record_fails_closed() {
        let d = dir("torn");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("1.round.commit"), "{\"attempt\":1").unwrap();
        assert!(load(&d, None).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn broken_lineage_is_rejected() {
        let d = dir("broken");
        commit(&d, &record(1, "a", "b")).unwrap();
        commit(&d, &record(2, "x", "c")).unwrap();
        assert!(load(&d, Some("a")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
