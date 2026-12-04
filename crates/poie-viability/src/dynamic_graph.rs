// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Dynamic task-graph authorization binding. A fresh authorization binds the
//! current state hash and the exact graph hash; reusing it for a different
//! graph or state fails closed.

use crate::scheduler::{schedule_tasks_with_capacity, ResourceRequirement, SchedulableTask, ScheduleReport};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct DynamicTask {
    pub id: String,
    pub duration_s: f64,
    pub resources: Vec<String>,
    pub predecessors: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DynamicGraph {
    pub tasks: Vec<DynamicTask>,
    pub resources: Vec<String>,
    pub capacities: Vec<usize>,
}

impl DynamicGraph {
    pub fn hash(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"poie.dynamic-graph/v1\x1f");
        for task in &self.tasks {
            hasher.update(task.id.as_bytes());
            hasher.update(task.duration_s.to_bits().to_be_bytes());
            for resource in &task.resources {
                hasher.update(resource.as_bytes());
                hasher.update(b"\x1e");
            }
            for predecessor in &task.predecessors {
                hasher.update(predecessor.to_be_bytes());
            }
            hasher.update(b"\x1d");
        }
        for (resource, capacity) in self.resources.iter().zip(&self.capacities) {
            hasher.update(resource.as_bytes());
            hasher.update(capacity.to_be_bytes());
        }
        format!("{:x}", hasher.finalize())
    }
    pub fn schedule(&self) -> Result<ScheduleReport, String> {
        let tasks = self
            .tasks
            .iter()
            .enumerate()
            .map(|(index, task)| SchedulableTask {
                plan_index: index,
                step_index: 0,
                process: task.id.clone(),
                duration_s: task.duration_s,
                requirement: ResourceRequirement::required(&task.resources),
                predecessors: task.predecessors.clone(),
            })
            .collect::<Vec<_>>();
        schedule_tasks_with_capacity(&tasks, &self.resources, &self.capacities).map_err(|error| format!("{error:?}"))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DynamicGraphAuthorization {
    pub authorization_id: String,
    pub state_hash: String,
    pub graph_hash: String,
    pub signature: String,
}

impl DynamicGraphAuthorization {
    fn signing_text(id: &str, state: &str, graph: &str) -> String {
        format!("poie.dynamic-graph-authorization/v1|{id}|{state}|{graph}")
    }
    fn signature_for(text: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"poie-dynamic-graph-issuer-key\x1f");
        hasher.update(text.as_bytes());
        format!("{:x}", hasher.finalize())
    }
    pub fn issue(authorization_id: &str, state_hash: &str, graph_hash: &str) -> Self {
        let text = Self::signing_text(authorization_id, state_hash, graph_hash);
        Self {
            authorization_id: authorization_id.into(),
            state_hash: state_hash.into(),
            graph_hash: graph_hash.into(),
            signature: Self::signature_for(&text),
        }
    }
    pub fn verify(&self, state_hash: &str, graph_hash: &str) -> Result<(), String> {
        if self.state_hash != state_hash {
            return Err("dynamic authorization state mismatch".into());
        }
        if self.graph_hash != graph_hash {
            return Err("dynamic authorization graph mismatch".into());
        }
        let expected = Self::signature_for(&Self::signing_text(&self.authorization_id, state_hash, graph_hash));
        if self.signature != expected {
            return Err("dynamic authorization signature mismatch".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct DynamicGraphController {
    directory: PathBuf,
}

impl DynamicGraphController {
    pub fn new(directory: impl AsRef<std::path::Path>) -> Self {
        Self { directory: directory.as_ref().to_path_buf() }
    }
    fn consumed_path(&self, authorization_id: &str) -> PathBuf {
        self.directory.join(format!("{authorization_id}.dynamic-graph.consumed"))
    }
    /// Verifies, atomically claims and schedules the graph. Reusing the same
    /// authorization for a second graph fails closed.
    pub fn execute(
        &self,
        authorization: &DynamicGraphAuthorization,
        state_hash: &str,
        graph: &DynamicGraph,
    ) -> Result<ScheduleReport, String> {
        let graph_hash = graph.hash();
        authorization.verify(state_hash, &graph_hash)?;
        std::fs::create_dir_all(&self.directory).map_err(|error| error.to_string())?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.consumed_path(&authorization.authorization_id))
            .map_err(|_| "dynamic authorization already consumed".to_string())?;
        graph.schedule()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph() -> DynamicGraph {
        DynamicGraph {
            tasks: vec![
                DynamicTask { id: "a".into(), duration_s: 2.0, resources: vec!["r1".into()], predecessors: vec![] },
                DynamicTask { id: "b".into(), duration_s: 1.0, resources: vec!["r1".into()], predecessors: vec![0] },
            ],
            resources: vec!["r1".into()],
            capacities: vec![1],
        }
    }

    fn dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("poie-dynamic-{name}-{}", std::process::id()))
    }

    #[test]
    fn fresh_authorization_binds_state_and_graph() {
        let graph = graph();
        let auth = DynamicGraphAuthorization::issue("auth-1", "state-1", &graph.hash());
        let report = DynamicGraphController::new(dir("bind")).execute(&auth, "state-1", &graph).unwrap();
        assert_eq!(report.makespan_s, 3.0);
        std::fs::remove_dir_all(dir("bind")).ok();
    }

    #[test]
    fn wrong_state_or_graph_is_rejected() {
        let graph = graph();
        let auth = DynamicGraphAuthorization::issue("auth-2", "state-1", &graph.hash());
        let controller = DynamicGraphController::new(dir("mismatch"));
        assert!(controller.execute(&auth, "state-2", &graph).is_err());
        let other = DynamicGraph { tasks: vec![], resources: vec!["r1".into()], capacities: vec![1] };
        assert!(controller.execute(&auth, "state-1", &other).is_err());
        std::fs::remove_dir_all(dir("mismatch")).ok();
    }

    #[test]
    fn replay_with_same_authorization_is_rejected() {
        let graph = graph();
        let auth = DynamicGraphAuthorization::issue("auth-3", "state-1", &graph.hash());
        let controller = DynamicGraphController::new(dir("replay"));
        assert!(controller.execute(&auth, "state-1", &graph).is_ok());
        assert!(controller.execute(&auth, "state-1", &graph).is_err());
        std::fs::remove_dir_all(dir("replay")).ok();
    }

    #[test]
    fn new_state_requires_new_authorization() {
        let graph = graph();
        let first = DynamicGraphAuthorization::issue("auth-4", "state-1", &graph.hash());
        let controller = DynamicGraphController::new(dir("next"));
        assert!(controller.execute(&first, "state-1", &graph).is_ok());
        let second = DynamicGraphAuthorization::issue("auth-5", "state-2", &graph.hash());
        assert!(controller.execute(&second, "state-2", &graph).is_ok());
        std::fs::remove_dir_all(dir("next")).ok();
    }
}
