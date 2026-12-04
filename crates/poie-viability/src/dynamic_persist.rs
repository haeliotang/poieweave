// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Append-only dynamic lineage persistence; loading is fail-closed.

use crate::dynamic_lineage::LineageRound;
use std::path::{Path, PathBuf};

pub fn append_round(directory: impl AsRef<Path>, round: &LineageRound) -> Result<PathBuf, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join("lineage.jsonl");
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&path).map_err(|e| e.to_string())?;
    let line = format!(
        "{{\"round\":{},\"from\":\"{}\",\"to\":\"{}\",\"group\":\"{}\",\"survived_s\":{:.6}}}\n",
        round.round, round.from_checkpoint_hash, round.to_checkpoint_hash, round.group_hash, round.survived_s
    );
    file.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(directory).and_then(|d| d.sync_all());
    Ok(path)
}

pub fn load_rounds(directory: impl AsRef<Path>) -> Result<Vec<LineageRound>, String> {
    let path = directory.as_ref().join("lineage.jsonl");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut rounds = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let value: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("malformed lineage line: {e}"))?;
        rounds.push(LineageRound {
            round: value["round"].as_u64().ok_or("missing round")? as usize,
            from_checkpoint_hash: value["from"].as_str().ok_or("missing from")?.to_string(),
            to_checkpoint_hash: value["to"].as_str().ok_or("missing to")?.to_string(),
            group_hash: value["group"].as_str().ok_or("missing group")?.to_string(),
            survived_s: value["survived_s"].as_f64().ok_or("missing survived_s")?,
        });
    }
    verify_chain(&rounds)?;
    Ok(rounds)
}

pub fn verify_chain(rounds: &[LineageRound]) -> Result<(), String> {
    for (index, round) in rounds.iter().enumerate() {
        if round.round != index + 1 {
            return Err(format!("lineage round order broken at {}", round.round));
        }
        if index > 0 && rounds[index - 1].to_checkpoint_hash != round.from_checkpoint_hash {
            return Err(format!("lineage predecessor mismatch at round {}", round.round));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-lineage-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    fn round(n: usize, from: &str, to: &str) -> LineageRound {
        LineageRound {
            round: n,
            from_checkpoint_hash: from.into(),
            to_checkpoint_hash: to.into(),
            group_hash: format!("g{n}"),
            survived_s: 10.0 * n as f64,
        }
    }
    #[test]
    fn append_and_reload_chain() {
        let d = dir("reload");
        append_round(&d, &round(1, "a", "b")).unwrap();
        append_round(&d, &round(2, "b", "c")).unwrap();
        let loaded = load_rounds(&d).unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[1].from_checkpoint_hash, "b");
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn broken_chain_is_rejected() {
        let d = dir("broken");
        append_round(&d, &round(1, "a", "b")).unwrap();
        append_round(&d, &round(2, "x", "c")).unwrap();
        assert!(load_rounds(&d).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn duplicate_round_is_rejected() {
        let d = dir("duplicate");
        append_round(&d, &round(1, "a", "b")).unwrap();
        append_round(&d, &round(1, "b", "c")).unwrap();
        assert!(load_rounds(&d).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
