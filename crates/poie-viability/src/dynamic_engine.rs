// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Controller that executes a newly authorized task graph through the canonical
//! event loop starting from a checkpoint state. The dynamic authorization binds
//! the original checkpoint hash and the exact graph hash.

use crate::dynamic_resume::{group_hash, DynamicResumeAuthorization};
use crate::engine::{
    register_trusted_choice_set_for_research, resume_engine_with_authorization, EngineError, EngineOptions,
    EngineOutcome, ExplicitRepairGroup, RepairCheckpoint, ReplanAuthorization, ReplanProposal,
};
use poie_ontology::model::Model;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Executes `group` through the canonical event loop from `checkpoint`. The
/// checkpoint is extended with the new task ids so the canonical resume
/// preflight accepts them; the extension is local to this call.
#[allow(clippy::too_many_arguments)]
pub fn resume_dynamic_graph(
    model: &Model,
    options: &EngineOptions<'_>,
    group: &ExplicitRepairGroup,
    checkpoint: &RepairCheckpoint,
    authorization: &DynamicResumeAuthorization,
) -> Result<EngineOutcome, EngineError> {
    authorization.verify(&checkpoint.state_hash, &group_hash(group)).map_err(EngineError)?;
    for task in &group.tasks {
        if checkpoint.completed_tasks.contains(&task.task_id) {
            return Err(EngineError(format!("dynamic graph replays completed task {}", task.task_id)));
        }
    }
    let mut extended = checkpoint.clone();
    for task in &group.tasks {
        if !extended.unfinished_tasks.contains(&task.task_id) {
            extended.unfinished_tasks.push(task.task_id.clone());
        }
    }
    extended.state_hash = extended.compute_state_hash();
    let task_robots: BTreeMap<String, Vec<String>> =
        group.tasks.iter().map(|task| (task.task_id.clone(), task.robot_alternatives.clone())).collect();
    let mut proposal = ReplanProposal {
        proposal_id: format!("dynamic-{}", authorization.authorization_id),
        execution_id: extended.execution_id.clone(),
        checkpoint_hash: extended.compute_state_hash(),
        group_id: extended.group_id.clone(),
        unfinished_task_ids: extended.unfinished_tasks.clone(),
        task_robots: task_robots.clone(),
        proposal_constraints: vec!["dynamic-graph".into()],
        choice_set_certificate_hash: String::new(),
        selected_candidate_hash: "dynamic-candidate".into(),
        choice_set_candidates: vec!["dynamic-candidate".into()],
        selected_candidate_resources: task_robots,
        planned_start_s: checkpoint.at_s,
        choice_set_certificate_payload: String::new(),
        protected_resume: false,
    };
    attach_certificate(&extended, &mut proposal);
    let signature = ReplanAuthorization::issue(
        &format!("dynamic-{}", authorization.authorization_id),
        &extended,
        &proposal,
        "ONE_SHOT_REPLAN",
    );
    resume_engine_with_authorization(model, options, group, &extended, &signature, &proposal)
}

fn attach_certificate(checkpoint: &RepairCheckpoint, proposal: &mut ReplanProposal) {
    let payload = serde_json::json!({
        "schema": "poie.recovery-choice-set-certificate/v2",
        "checkpoint_hash": checkpoint.compute_state_hash(),
        "execution_id": checkpoint.execution_id,
        "feasible_candidates": [proposal.selected_candidate_hash.clone()],
        "payloads": {
            proposal.selected_candidate_hash.clone(): {
                "resources": proposal.task_robots.clone(),
                "planned_start_s": proposal.planned_start_s,
            }
        },
    })
    .to_string();
    let mut hasher = Sha256::new();
    hasher.update(b"poie.choice-set-certificate/v1\x1f");
    hasher.update(payload.as_bytes());
    let certificate_hash = format!("{:x}", hasher.finalize());
    proposal.choice_set_certificate_hash = certificate_hash.clone();
    proposal.choice_set_certificate_payload = payload;
    register_trusted_choice_set_for_research(&certificate_hash);
}
