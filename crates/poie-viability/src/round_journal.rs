// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Atomic attempt+lineage journal for dynamic rounds.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoundJournalEntry {
    pub execution_id: String,
    pub attempt: u32,
    pub authorization_id: String,
    pub graph_hash: String,
    pub from_checkpoint_hash: String,
    pub to_checkpoint_hash: String,
    pub survived_s: f64,
}

pub fn append(directory: impl AsRef<Path>, entry: &RoundJournalEntry) -> Result<PathBuf, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join("round-journal.jsonl");
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| e.to_string())?;
    let line = serde_json::to_string(entry).map_err(|e| e.to_string())?;
    file.write_all(format!("{line}\n").as_bytes()).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn load(
    directory: impl AsRef<Path>,
    expected_initial_hash: Option<&str>,
) -> Result<Vec<RoundJournalEntry>, String> {
    let path = directory.as_ref().join("round-journal.jsonl");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut entries = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        entries.push(serde_json::from_str(line).map_err(|e| format!("malformed round journal: {e}"))?);
    }
    verify(&entries, expected_initial_hash)?;
    Ok(entries)
}

pub fn verify(entries: &[RoundJournalEntry], expected_initial_hash: Option<&str>) -> Result<(), String> {
    let mut seen_attempts = std::collections::BTreeSet::new();
    let mut seen_auth = std::collections::BTreeSet::new();
    for (index, entry) in entries.iter().enumerate() {
        if !seen_attempts.insert(entry.attempt) {
            return Err(format!("duplicate attempt {}", entry.attempt));
        }
        if entry.attempt as usize != index + 1 {
            return Err(format!("attempt order broken at {}", entry.attempt));
        }
        if !seen_auth.insert(entry.authorization_id.clone()) {
            return Err(format!("duplicate authorization {}", entry.authorization_id));
        }
        if index == 0 {
            if let Some(expected) = expected_initial_hash {
                if entry.from_checkpoint_hash != expected {
                    return Err("round journal initial checkpoint mismatch".into());
                }
            }
        } else if entries[index - 1].to_checkpoint_hash != entry.from_checkpoint_hash {
            return Err(format!("round journal lineage mismatch at attempt {}", entry.attempt));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-journal-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn entry(attempt: u32, from: &str, to: &str) -> RoundJournalEntry {
        RoundJournalEntry {
            execution_id: "exec".into(),
            attempt,
            authorization_id: format!("auth-{attempt}"),
            graph_hash: format!("g{attempt}"),
            from_checkpoint_hash: from.into(),
            to_checkpoint_hash: to.into(),
            survived_s: attempt as f64,
        }
    }
    #[test]
    fn append_and_reload_journal() {
        let d = dir("reload");
        append(&d, &entry(1, "a", "b")).unwrap();
        append(&d, &entry(2, "b", "c")).unwrap();
        let loaded = load(&d, Some("a")).unwrap();
        assert_eq!(loaded.len(), 2);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn duplicate_attempt_or_authorization_is_rejected() {
        let d = dir("duplicate");
        append(&d, &entry(1, "a", "b")).unwrap();
        append(&d, &entry(1, "b", "c")).unwrap();
        assert!(load(&d, Some("a")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn broken_lineage_is_rejected() {
        let d = dir("broken");
        append(&d, &entry(1, "a", "b")).unwrap();
        append(&d, &entry(2, "x", "c")).unwrap();
        assert!(load(&d, Some("a")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn malformed_line_is_rejected() {
        let d = dir("malformed");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("round-journal.jsonl"), "{\"attempt\":").unwrap();
        assert!(load(&d, None).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
