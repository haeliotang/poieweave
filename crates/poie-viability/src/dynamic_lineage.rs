// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! In-memory multi-round dynamic lineage. Each round links a new checkpoint to
//! the previous state hash; a dynamic authorization only accepts its own round.

use crate::engine::{EngineOutcome, EngineTermination, ExplicitRepairGroup, RepairCheckpoint};
use poie_ontology::model::AssetStatus;

#[derive(Clone, Debug, PartialEq)]
pub struct LineageRound {
    pub round: usize,
    pub from_checkpoint_hash: String,
    pub to_checkpoint_hash: String,
    pub group_hash: String,
    pub survived_s: f64,
}

/// Builds the next checkpoint from a completed dynamic round. The previous
/// state hash becomes the new checkpoint's `predecessor_hash`.
pub fn next_checkpoint(
    previous: &RepairCheckpoint,
    outcome: &EngineOutcome,
    group: &ExplicitRepairGroup,
) -> RepairCheckpoint {
    let mut next = previous.clone();
    next.at_s = outcome.survived_s;
    next.remaining_horizon_s = (previous.remaining_horizon_s - (outcome.survived_s - previous.at_s)).max(0.0);
    next.inventory = outcome.final_inventory.clone();
    next.trace_history.extend(outcome.trace.clone());
    for task in &group.tasks {
        if !next.completed_tasks.contains(&task.task_id) {
            next.completed_tasks.push(task.task_id.clone());
        }
    }
    next.unfinished_tasks.clear();
    next.active_dependencies.clear();
    next.asset_statuses.insert(group.restoration_target.clone(), AssetStatus::Available);
    next.group_status = "dynamic_round_completed".into();
    next.predecessor_hash = previous.state_hash.clone();
    next.state_hash = next.compute_state_hash();
    next
}

pub fn round_record(
    round: usize,
    previous: &RepairCheckpoint,
    next: &RepairCheckpoint,
    group_hash: &str,
    outcome: &EngineOutcome,
) -> LineageRound {
    LineageRound {
        round,
        from_checkpoint_hash: previous.state_hash.clone(),
        to_checkpoint_hash: next.state_hash.clone(),
        group_hash: group_hash.into(),
        survived_s: outcome.survived_s,
    }
}

/// Validates that a checkpoint belongs to the previous lineage link.
pub fn verify_link(previous: &RepairCheckpoint, next: &RepairCheckpoint) -> Result<(), String> {
    if next.predecessor_hash != previous.state_hash {
        return Err("dynamic lineage predecessor mismatch".into());
    }
    Ok(())
}

pub fn completed(outcome: &EngineOutcome) -> bool {
    matches!(outcome.termination, EngineTermination::CompletedHorizon)
}
