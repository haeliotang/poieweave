// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! One auditable dynamic round: fresh graph authorization, bounded attempt
//! slot, canonical execution, and lineage checkpoint linkage.

use crate::dynamic_engine::resume_dynamic_graph;
use crate::dynamic_lineage::{next_checkpoint, round_record, LineageRound};
use crate::dynamic_resume::{group_hash, DynamicResumeAuthorization};
use crate::engine::{
    AttemptClaim, EngineError, EngineOptions, EngineOutcome, ExplicitRepairGroup, FileAttemptLedger, RepairCheckpoint,
};
use poie_ontology::model::Model;

#[derive(Clone, Debug)]
pub struct DynamicRoundResult {
    pub outcome: EngineOutcome,
    pub next_checkpoint: RepairCheckpoint,
    pub round: LineageRound,
    pub attempt: u32,
}

/// Runs one dynamic round. The authorization is checked twice: once here for
/// the checkpoint/graph binding and attempt identity, and once by the canonical
/// dynamic executor.
#[allow(clippy::too_many_arguments)]
pub fn run_dynamic_round(
    model: &Model,
    options: &EngineOptions<'_>,
    group: &ExplicitRepairGroup,
    checkpoint: &RepairCheckpoint,
    authorization: &DynamicResumeAuthorization,
    ledger: &FileAttemptLedger,
    max_attempts: u32,
) -> Result<DynamicRoundResult, EngineError> {
    let graph_hash = group_hash(group);
    authorization.verify(&checkpoint.state_hash, &graph_hash).map_err(EngineError)?;
    let attempt = match ledger
        .claim_attempt(&checkpoint.execution_id, &authorization.authorization_id, max_attempts)
        .map_err(EngineError)?
    {
        AttemptClaim::Granted(attempt) => attempt,
        AttemptClaim::Exhausted(maximum) => {
            return Err(EngineError(format!("dynamic attempt budget exhausted ({maximum})")))
        }
        AttemptClaim::AlreadyCommitted => return Err(EngineError("dynamic execution already committed".into())),
        AttemptClaim::Duplicate => return Err(EngineError("dynamic authorization already used".into())),
    };
    let outcome = resume_dynamic_graph(model, options, group, checkpoint, authorization)?;
    if !matches!(outcome.termination, crate::engine::EngineTermination::CompletedHorizon) {
        return Err(EngineError(format!("dynamic round did not complete: {:?}", outcome.termination)));
    }
    let next = next_checkpoint(checkpoint, &outcome, group);
    let round = round_record(attempt as usize, checkpoint, &next, &graph_hash, &outcome);
    Ok(DynamicRoundResult { outcome, next_checkpoint: next, round, attempt })
}
