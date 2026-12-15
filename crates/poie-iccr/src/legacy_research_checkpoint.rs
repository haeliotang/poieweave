// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 7 slice: migrate the historical phase21r research checkpoint payload
//! (`audit/phase21r/external/checkpoint.json`) into a canonical v12
//! `RepairCheckpoint`. The mapping is explicit and lossy: the legacy payload
//! carries scalar counts and a short state hash, so a new canonical commitment
//! is computed and the legacy hash is preserved in provenance.

use poie_ontology::model::AssetStatus;
use poie_viability::engine::RepairCheckpoint;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Phase21rLegacyCheckpoint {
    pub at: u64,
    pub completed_a: u32,
    pub unfinished_b: u32,
    pub failed_asset: String,
    pub inventory: f64,
    pub restoration_target: String,
    pub state_hash: String,
}

pub fn migrate_phase21r_checkpoint(raw: &str) -> Result<RepairCheckpoint, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|error| format!("invalid legacy json: {error}"))?;
    let legacy = Phase21rLegacyCheckpoint {
        at: value.get("at").and_then(|v| v.as_u64()).ok_or("missing at")?,
        completed_a: value.get("completed_A").and_then(|v| v.as_u64()).ok_or("missing completed_A")? as u32,
        unfinished_b: value.get("unfinished_B").and_then(|v| v.as_u64()).ok_or("missing unfinished_B")? as u32,
        failed_asset: value.get("failed_asset").and_then(|v| v.as_str()).ok_or("missing failed_asset")?.to_string(),
        inventory: value.get("inventory").and_then(|v| v.as_f64()).ok_or("missing inventory")?,
        restoration_target: value
            .get("restoration_target")
            .and_then(|v| v.as_str())
            .ok_or("missing restoration_target")?
            .to_string(),
        state_hash: value.get("state_hash").and_then(|v| v.as_str()).ok_or("missing state_hash")?.to_string(),
    };
    if legacy.state_hash.len() != 16 || !legacy.state_hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("legacy state_hash must be 16 hex characters".into());
    }
    if !legacy.inventory.is_finite() || legacy.inventory < 0.0 {
        return Err("invalid legacy inventory".into());
    }
    let completed_tasks = (0..legacy.completed_a).map(|index| format!("legacy-A-{index}")).collect();
    let unfinished_tasks = (0..legacy.unfinished_b).map(|index| format!("legacy-B-{index}")).collect();
    let mut checkpoint = RepairCheckpoint {
        execution_id: "legacy-phase21r".into(),
        group_id: "legacy-phase21r".into(),
        checkpoint_sequence: 1,
        at_s: legacy.at as f64,
        asset_statuses: BTreeMap::from([(legacy.failed_asset.clone(), AssetStatus::Failed)]),
        inventory: BTreeMap::from([("legacy-inventory-total".to_string(), legacy.inventory)]),
        completed_tasks,
        unfinished_tasks,
        selected_resources: BTreeMap::new(),
        active_dependencies: Vec::new(),
        applied_failures: Vec::new(),
        pending_failures: Vec::new(),
        remaining_failures: Vec::new(),
        group_status: "INTERRUPTED".into(),
        restoration_target: legacy.restoration_target.clone(),
        event_sequence: 0,
        event_batch_sequence: 0,
        remaining_horizon_s: 0.0,
        trace_history: Vec::new(),
        completed_plans: Vec::new(),
        completed_planning_base: BTreeMap::new(),
        source_environment: format!("phase21r-external-checkpoint;legacy_state_hash={}", legacy.state_hash),
        state_hash: String::new(),
        predecessor_hash: String::new(),
    };
    checkpoint.state_hash = checkpoint.compute_state_hash();
    Ok(checkpoint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase21r_payload_maps_to_canonical_checkpoint() {
        let raw = r#"{"at":9000,"completed_A":1,"unfinished_B":1,"failed_asset":"robot-m1","inventory":1.0,"restoration_target":"a-lathe","state_hash":"9c8087f2d722ab30"}"#;
        let checkpoint = migrate_phase21r_checkpoint(raw).expect("migrate");
        assert_eq!(checkpoint.at_s, 9000.0);
        assert_eq!(checkpoint.completed_tasks.len(), 1);
        assert_eq!(checkpoint.unfinished_tasks.len(), 1);
        assert_eq!(checkpoint.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
        assert_eq!(checkpoint.inventory.get("legacy-inventory-total"), Some(&1.0));
        assert_eq!(checkpoint.restoration_target, "a-lathe");
        assert!(checkpoint.source_environment.contains("9c8087f2d722ab30"));
        assert!(checkpoint.state_hash.len() >= 16 && checkpoint.state_hash.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(migrate_phase21r_checkpoint(r#"{"at":1}"#).is_err());
        assert!(migrate_phase21r_checkpoint(
            r#"{"at":1,"completed_A":0,"unfinished_B":0,"failed_asset":"x","inventory":1,"restoration_target":"y","state_hash":"zz"}"#
        )
        .is_err());
    }
}
