// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Complete, verifiable serialization of `RepairCheckpoint`.

use crate::closure::Plan;
use crate::engine::{EngineTrace, RepairCheckpoint};
use crate::survival::FailureEvent;
use poie_ontology::model::AssetStatus;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FullCheckpointSnapshot {
    pub schema: String,
    pub execution_id: String,
    pub group_id: String,
    pub checkpoint_sequence: u64,
    pub at_s: f64,
    pub asset_statuses: BTreeMap<String, AssetStatus>,
    pub inventory: BTreeMap<String, f64>,
    pub completed_tasks: Vec<String>,
    pub unfinished_tasks: Vec<String>,
    pub selected_resources: BTreeMap<String, Vec<String>>,
    pub active_dependencies: Vec<String>,
    pub applied_failures: Vec<FailureEvent>,
    pub pending_failures: Vec<FailureEvent>,
    pub remaining_failures: Vec<FailureEvent>,
    pub group_status: String,
    pub restoration_target: String,
    pub event_sequence: usize,
    pub event_batch_sequence: usize,
    pub remaining_horizon_s: f64,
    pub trace_history: Vec<EngineTrace>,
    pub completed_plans: Vec<Plan>,
    pub completed_planning_base: BTreeMap<String, f64>,
    pub source_environment: String,
    pub state_hash: String,
    pub predecessor_hash: String,
}

impl FullCheckpointSnapshot {
    pub fn from_checkpoint(checkpoint: &RepairCheckpoint) -> Self {
        Self {
            schema: "poie.full-checkpoint/v1".into(),
            execution_id: checkpoint.execution_id.clone(),
            group_id: checkpoint.group_id.clone(),
            checkpoint_sequence: checkpoint.checkpoint_sequence,
            at_s: checkpoint.at_s,
            asset_statuses: checkpoint.asset_statuses.clone(),
            inventory: checkpoint.inventory.clone(),
            completed_tasks: checkpoint.completed_tasks.clone(),
            unfinished_tasks: checkpoint.unfinished_tasks.clone(),
            selected_resources: checkpoint.selected_resources.clone(),
            active_dependencies: checkpoint.active_dependencies.clone(),
            applied_failures: checkpoint.applied_failures.clone(),
            pending_failures: checkpoint.pending_failures.clone(),
            remaining_failures: checkpoint.remaining_failures.clone(),
            group_status: checkpoint.group_status.clone(),
            restoration_target: checkpoint.restoration_target.clone(),
            event_sequence: checkpoint.event_sequence,
            event_batch_sequence: checkpoint.event_batch_sequence,
            remaining_horizon_s: checkpoint.remaining_horizon_s,
            trace_history: checkpoint.trace_history.clone(),
            completed_plans: checkpoint.completed_plans.clone(),
            completed_planning_base: checkpoint.completed_planning_base.clone(),
            source_environment: checkpoint.source_environment.clone(),
            state_hash: checkpoint.state_hash.clone(),
            predecessor_hash: checkpoint.predecessor_hash.clone(),
        }
    }
    pub fn to_checkpoint(&self) -> Result<RepairCheckpoint, String> {
        if self.schema != "poie.full-checkpoint/v1" {
            return Err("unsupported full checkpoint schema".into());
        }
        let checkpoint = RepairCheckpoint {
            execution_id: self.execution_id.clone(),
            group_id: self.group_id.clone(),
            checkpoint_sequence: self.checkpoint_sequence,
            at_s: self.at_s,
            asset_statuses: self.asset_statuses.clone(),
            inventory: self.inventory.clone(),
            completed_tasks: self.completed_tasks.clone(),
            unfinished_tasks: self.unfinished_tasks.clone(),
            selected_resources: self.selected_resources.clone(),
            active_dependencies: self.active_dependencies.clone(),
            applied_failures: self.applied_failures.clone(),
            pending_failures: self.pending_failures.clone(),
            remaining_failures: self.remaining_failures.clone(),
            group_status: self.group_status.clone(),
            restoration_target: self.restoration_target.clone(),
            event_sequence: self.event_sequence,
            event_batch_sequence: self.event_batch_sequence,
            remaining_horizon_s: self.remaining_horizon_s,
            trace_history: self.trace_history.clone(),
            completed_plans: self.completed_plans.clone(),
            completed_planning_base: self.completed_planning_base.clone(),
            source_environment: self.source_environment.clone(),
            state_hash: self.state_hash.clone(),
            predecessor_hash: self.predecessor_hash.clone(),
        };
        if checkpoint.compute_state_hash() != checkpoint.state_hash {
            return Err("full checkpoint state hash mismatch".into());
        }
        Ok(checkpoint)
    }
}

pub fn save(directory: impl AsRef<Path>, checkpoint: &RepairCheckpoint) -> Result<PathBuf, String> {
    let directory = directory.as_ref();
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join("full-checkpoint.json");
    let tmp = directory.join("full-checkpoint.json.tmp");
    let snapshot = FullCheckpointSnapshot::from_checkpoint(checkpoint);
    let body = format!("{}\n", serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())?);
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    let _ = std::fs::File::open(directory).and_then(|d| d.sync_all());
    Ok(path)
}

pub fn load(directory: impl AsRef<Path>, expected_predecessor: Option<&str>) -> Result<RepairCheckpoint, String> {
    let raw = std::fs::read_to_string(directory.as_ref().join("full-checkpoint.json")).map_err(|e| e.to_string())?;
    let snapshot: FullCheckpointSnapshot =
        serde_json::from_str(&raw).map_err(|e| format!("malformed full checkpoint: {e}"))?;
    if let Some(expected) = expected_predecessor {
        if snapshot.predecessor_hash != expected {
            return Err("full checkpoint predecessor mismatch".into());
        }
    }
    snapshot.to_checkpoint()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn checkpoint() -> RepairCheckpoint {
        let mut cp = RepairCheckpoint {
            execution_id: "exec".into(),
            group_id: "g".into(),
            checkpoint_sequence: 2,
            at_s: 100.0,
            asset_statuses: BTreeMap::from([("robot-m1".to_string(), AssetStatus::Failed)]),
            inventory: BTreeMap::from([("electric-energy".to_string(), 42.0)]),
            completed_tasks: vec!["A".into()],
            unfinished_tasks: vec!["B".into()],
            selected_resources: BTreeMap::new(),
            active_dependencies: vec!["robot-m2".into()],
            applied_failures: vec![FailureEvent { at_s: 90.0, asset: "robot-m1".into() }],
            pending_failures: vec![],
            remaining_failures: vec![],
            group_status: "interrupted".into(),
            restoration_target: "a-lathe".into(),
            event_sequence: 4,
            event_batch_sequence: 2,
            remaining_horizon_s: 900.0,
            trace_history: vec![],
            completed_plans: vec![],
            completed_planning_base: BTreeMap::new(),
            source_environment: String::new(),
            state_hash: String::new(),
            predecessor_hash: "prev".into(),
        };
        cp.state_hash = cp.compute_state_hash();
        cp
    }
    fn dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "poie-fullcp-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }
    #[test]
    fn full_checkpoint_roundtrip() {
        let d = dir("roundtrip");
        let cp = checkpoint();
        save(&d, &cp).unwrap();
        let loaded = load(&d, Some("prev")).unwrap();
        assert_eq!(loaded.compute_state_hash(), cp.state_hash);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn tampered_inventory_is_rejected() {
        let d = dir("tamper");
        let cp = checkpoint();
        save(&d, &cp).unwrap();
        let path = d.join("full-checkpoint.json");
        let mut value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        value["inventory"]["electric-energy"] = serde_json::json!(0.0);
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
        assert!(load(&d, None).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn predecessor_mismatch_is_rejected() {
        let d = dir("pred");
        let cp = checkpoint();
        save(&d, &cp).unwrap();
        assert!(load(&d, Some("other")).is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}
