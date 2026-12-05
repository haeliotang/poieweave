// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Two-phase round transaction: begin writes a pending record, commit renames
//! it to committed. Loading with a pending record fails closed.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundTx {
    pub attempt: u32,
    pub authorization_id: String,
    pub graph_hash: String,
    pub from_checkpoint_hash: String,
    pub to_checkpoint_hash: String,
    pub survived_s: f64,
}

pub fn begin(directory: impl AsRef<Path>, tx: &RoundTx) -> Result<PathBuf, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join(format!("{}.round.pending", tx.attempt));
    if path.exists() {
        return Err("round transaction already pending".into());
    }
    let body = serde_json::to_string(tx).map_err(|e| e.to_string())?;
    let tmp = directory.join(format!("{}.round.pending.tmp", tx.attempt));
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(directory).and_then(|d| d.sync_all());
    Ok(path)
}

pub fn commit(directory: impl AsRef<Path>, attempt: u32) -> Result<PathBuf, String> {
    let directory = directory.as_ref();
    let pending = directory.join(format!("{attempt}.round.pending"));
    let committed = directory.join(format!("{attempt}.round.committed"));
    if !pending.exists() {
        return Err("no pending round transaction".into());
    }
    std::fs::rename(&pending, &committed).map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(directory).and_then(|d| d.sync_all());
    Ok(committed)
}

pub fn load(directory: impl AsRef<Path>, expected_initial: Option<&str>) -> Result<Vec<RoundTx>, String> {
    let directory = directory.as_ref();
    let entries = std::fs::read_dir(directory);
    let Ok(entries) = entries else {
        return Ok(Vec::new());
    };
    let mut pending = false;
    let mut committed = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".round.pending") {
            pending = true;
        } else if name.ends_with(".round.committed") {
            let raw = std::fs::read_to_string(entry.path()).map_err(|e| e.to_string())?;
            committed
                .push(serde_json::from_str::<RoundTx>(&raw).map_err(|e| format!("malformed committed round: {e}"))?);
        }
    }
    if pending {
        return Err("incomplete round transaction pending".into());
    }
    committed.sort_by_key(|tx| tx.attempt);
    for (index, tx) in committed.iter().enumerate() {
        if tx.attempt as usize != index + 1 {
            return Err(format!("round transaction order broken at {}", tx.attempt));
        }
        if index == 0 {
            if let Some(expected) = expected_initial {
                if tx.from_checkpoint_hash != expected {
                    return Err("round transaction initial checkpoint mismatch".into());
                }
            }
        } else if committed[index - 1].to_checkpoint_hash != tx.from_checkpoint_hash {
            return Err(format!("round transaction lineage mismatch at {}", tx.attempt));
        }
    }
    Ok(committed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-roundtx-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn tx(attempt: u32, from: &str, to: &str) -> RoundTx {
        RoundTx {
            attempt,
            authorization_id: format!("a{attempt}"),
            graph_hash: format!("g{attempt}"),
            from_checkpoint_hash: from.into(),
            to_checkpoint_hash: to.into(),
            survived_s: 1.0,
        }
    }
    #[test]
    fn begin_then_commit_is_loadable() {
        let d = dir("commit");
        begin(&d, &tx(1, "a", "b")).unwrap();
        commit(&d, 1).unwrap();
        assert_eq!(load(&d, Some("a")).unwrap().len(), 1);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn pending_without_commit_fails_closed() {
        let d = dir("pending");
        begin(&d, &tx(1, "a", "b")).unwrap();
        assert!(load(&d, Some("a")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn broken_lineage_is_rejected() {
        let d = dir("broken");
        begin(&d, &tx(1, "a", "b")).unwrap();
        commit(&d, 1).unwrap();
        begin(&d, &tx(2, "x", "c")).unwrap();
        commit(&d, 2).unwrap();
        assert!(load(&d, Some("a")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
