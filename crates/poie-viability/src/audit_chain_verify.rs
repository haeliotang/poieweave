// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Independent on-disk verification of the lease/gate/round/journal/bundle
//! audit chain. Reconstructs the chain from files only.

use crate::gate_recovery;
use crate::round_bundle;
use crate::round_journal;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct ChainReport {
    pub attempts: u32,
    pub gates_completed: usize,
    pub final_checkpoint_hash: String,
}

pub fn verify(directory: impl AsRef<Path>, expected_initial_hash: &str) -> Result<ChainReport, String> {
    let directory = directory.as_ref();
    let journal = round_journal::load(directory.join("journal"), Some(expected_initial_hash))?;
    let bundles = round_bundle::load(directory.join("bundle"))?;
    if journal.len() != bundles.len() {
        return Err(format!("journal/bundle count mismatch: {} vs {}", journal.len(), bundles.len()));
    }
    let mut gates_completed = 0;
    let gate_dir = directory.join("gate");
    if gate_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(&gate_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.ends_with(".owned-gate.json") {
                    continue;
                }
                let raw = std::fs::read_to_string(entry.path()).map_err(|e| e.to_string())?;
                let record: gate_recovery::OwnedGate = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
                if record.outcome != "completed" {
                    return Err(format!("gate not completed: {}", record.authorization_id));
                }
                gates_completed += 1;
            }
        }
        if gates_completed != journal.len() {
            return Err(format!("gate count mismatch: {gates_completed} vs {}", journal.len()));
        }
    }
    for (index, ((checkpoint, bundle_round), entry)) in bundles.iter().zip(journal.iter()).enumerate() {
        if bundle_round.attempt != entry.attempt {
            return Err(format!("attempt mismatch at {index}"));
        }
        if bundle_round.authorization_id != entry.authorization_id {
            return Err(format!("authorization mismatch at {}", entry.attempt));
        }
        if bundle_round.to_checkpoint_hash != entry.to_checkpoint_hash {
            return Err(format!("to-hash mismatch at {}", entry.attempt));
        }
        if checkpoint.predecessor_hash != entry.from_checkpoint_hash {
            return Err(format!("checkpoint predecessor mismatch at {}", entry.attempt));
        }
        if checkpoint.state_hash != entry.to_checkpoint_hash {
            return Err(format!("checkpoint state hash mismatch at {}", entry.attempt));
        }
    }
    Ok(ChainReport {
        attempts: journal.len() as u32,
        gates_completed,
        final_checkpoint_hash: journal.last().map(|entry| entry.to_checkpoint_hash.clone()).unwrap_or_default(),
    })
}
