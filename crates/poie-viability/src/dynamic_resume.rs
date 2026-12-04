// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Controller-level dynamic resume: a new task graph is authorized against a
//! canonical checkpoint state hash and scheduled from the checkpoint time.

use crate::engine::{ExplicitRepairGroup, RepairCheckpoint};
use crate::scheduler::{schedule_tasks_with_capacity, ResourceRequirement, SchedulableTask, ScheduleReport};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq)]
pub struct DynamicResumeAuthorization {
    pub authorization_id: String,
    pub checkpoint_hash: String,
    pub group_hash: String,
    pub signature: String,
}

impl DynamicResumeAuthorization {
    fn text(id: &str, checkpoint: &str, group: &str) -> String {
        format!("poie.dynamic-resume/v1|{id}|{checkpoint}|{group}")
    }
    fn sign(text: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"poie-dynamic-resume-issuer-key\x1f");
        hasher.update(text.as_bytes());
        format!("{:x}", hasher.finalize())
    }
    pub fn issue(authorization_id: &str, checkpoint_hash: &str, group_hash: &str) -> Self {
        let signature = Self::sign(&Self::text(authorization_id, checkpoint_hash, group_hash));
        Self {
            authorization_id: authorization_id.into(),
            checkpoint_hash: checkpoint_hash.into(),
            group_hash: group_hash.into(),
            signature,
        }
    }
    pub fn verify(&self, checkpoint_hash: &str, group_hash: &str) -> Result<(), String> {
        if self.checkpoint_hash != checkpoint_hash {
            return Err("dynamic resume checkpoint mismatch".into());
        }
        if self.group_hash != group_hash {
            return Err("dynamic resume group mismatch".into());
        }
        if self.signature != Self::sign(&Self::text(&self.authorization_id, checkpoint_hash, group_hash)) {
            return Err("dynamic resume signature mismatch".into());
        }
        Ok(())
    }
}

pub fn group_hash(group: &ExplicitRepairGroup) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"poie.dynamic-resume-group/v1\x1f");
    hasher.update(group.group_id.as_bytes());
    hasher.update(group.restoration_target.as_bytes());
    for task in &group.tasks {
        hasher.update(task.task_id.as_bytes());
        hasher.update(task.process.as_bytes());
        hasher.update(task.duration_s.to_bits().to_be_bytes());
        for robot in &task.robot_alternatives {
            hasher.update(robot.as_bytes());
        }
        for required in &task.requires {
            hasher.update(required.as_bytes());
        }
        for step in &task.steps {
            hasher.update(step.process.as_bytes());
            hasher.update(step.duration_s.to_bits().to_be_bytes());
        }
        hasher.update(b"\x1d");
    }
    format!("{:x}", hasher.finalize())
}

#[derive(Clone, Debug, PartialEq)]
pub struct DynamicResumeOutcome {
    pub makespan_s: f64,
    pub start_s: f64,
    pub scheduled_tasks: Vec<String>,
    pub schedule: ScheduleReport,
}

pub fn authorize_and_schedule(
    checkpoint: &RepairCheckpoint,
    group: &ExplicitRepairGroup,
    authorization: &DynamicResumeAuthorization,
    resources: &[String],
    capacities: &[usize],
) -> Result<DynamicResumeOutcome, String> {
    let graph_hash = group_hash(group);
    authorization.verify(&checkpoint.state_hash, &graph_hash)?;
    for task in &group.tasks {
        if checkpoint.completed_tasks.contains(&task.task_id) {
            return Err(format!("completed task {} cannot be replayed", task.task_id));
        }
    }
    let mut name_to_index = std::collections::BTreeMap::new();
    for (index, task) in group.tasks.iter().enumerate() {
        name_to_index.insert(task.task_id.clone(), index);
    }
    let mut schedulable = Vec::new();
    for (index, task) in group.tasks.iter().enumerate() {
        let predecessors = task
            .requires
            .iter()
            .map(|required| name_to_index.get(required).copied().ok_or_else(|| format!("unknown task {required}")))
            .collect::<Result<Vec<_>, _>>()?;
        let duration =
            if task.steps.is_empty() { task.duration_s } else { task.steps.iter().map(|step| step.duration_s).sum() };
        let required = if task.robot_alternatives.is_empty() { Vec::new() } else { task.robot_alternatives.clone() };
        schedulable.push(SchedulableTask {
            plan_index: index,
            step_index: 0,
            process: task.process.clone(),
            duration_s: duration,
            requirement: ResourceRequirement::required(&required),
            predecessors,
        });
    }
    let schedule =
        schedule_tasks_with_capacity(&schedulable, resources, capacities).map_err(|error| format!("{error:?}"))?;
    Ok(DynamicResumeOutcome {
        makespan_s: schedule.makespan_s,
        start_s: checkpoint.at_s,
        scheduled_tasks: group.tasks.iter().map(|task| task.task_id.clone()).collect(),
        schedule,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{ExplicitRepairTask, RepairLifecycleMode};

    fn checkpoint() -> RepairCheckpoint {
        let mut checkpoint = RepairCheckpoint {
            execution_id: "exec".into(),
            group_id: "g".into(),
            checkpoint_sequence: 1,
            at_s: 100.0,
            asset_statuses: Default::default(),
            inventory: Default::default(),
            completed_tasks: vec![],
            unfinished_tasks: vec![],
            selected_resources: Default::default(),
            active_dependencies: vec![],
            applied_failures: vec![],
            pending_failures: vec![],
            remaining_failures: vec![],
            group_status: "interrupted".into(),
            restoration_target: "a-lathe".into(),
            event_sequence: 0,
            event_batch_sequence: 0,
            remaining_horizon_s: 1000.0,
            trace_history: vec![],
            completed_plans: vec![],
            completed_planning_base: Default::default(),
            source_environment: String::new(),
            state_hash: "state-1".into(),
            predecessor_hash: String::new(),
        };
        checkpoint.state_hash = checkpoint.compute_state_hash();
        checkpoint
    }
    fn group() -> ExplicitRepairGroup {
        ExplicitRepairGroup {
            group_id: "g".into(),
            restoration_target: "a-lathe".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks: vec![ExplicitRepairTask {
                task_id: "new".into(),
                process: "p".into(),
                duration_s: 5.0,
                robot_alternatives: vec!["r1".into()],
                requires: vec![],
                steps: vec![],
            }],
        }
    }
    fn dir(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("poie-dynresume-{name}-{}", std::process::id()))
    }

    #[test]
    fn authorized_new_group_schedules_from_checkpoint() {
        let cp = checkpoint();
        let g = group();
        let auth = DynamicResumeAuthorization::issue("a1", &cp.state_hash, &group_hash(&g));
        let out = authorize_and_schedule(&cp, &g, &auth, &["r1".into()], &[1]).unwrap();
        assert_eq!(out.start_s, 100.0);
        assert_eq!(out.makespan_s, 5.0);
    }
    #[test]
    fn wrong_group_or_checkpoint_rejected() {
        let cp = checkpoint();
        let g = group();
        let auth = DynamicResumeAuthorization::issue("a2", &cp.state_hash, &group_hash(&g));
        let mut other = group();
        other.tasks[0].duration_s = 9.0;
        assert!(authorize_and_schedule(&cp, &other, &auth, &["r1".into()], &[1]).is_err());
        assert!(authorize_and_schedule(&cp, &g, &auth, &["r1".into()], &[1]).is_ok());
        let mut bad = cp;
        bad.state_hash = "other".into();
        assert!(authorize_and_schedule(&bad, &g, &auth, &["r1".into()], &[1]).is_err());
    }
    #[test]
    fn completed_task_replay_rejected() {
        let mut cp = checkpoint();
        cp.completed_tasks = vec!["new".into()];
        let g = group();
        let auth = DynamicResumeAuthorization::issue("a3", &cp.state_hash, &group_hash(&g));
        assert!(authorize_and_schedule(&cp, &g, &auth, &["r1".into()], &[1]).is_err());
        let _ = dir("unused");
    }
}
