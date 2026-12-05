// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Crash-injection helper: write a checkpoint snapshot and sleep.

use poie_viability::checkpoint_full::{save, FullCheckpointSnapshot};
use poie_viability::engine::RepairCheckpoint;
use std::collections::BTreeMap;

fn checkpoint(at_s: f64) -> RepairCheckpoint {
    let mut cp = RepairCheckpoint {
        execution_id: "crash-exec".into(),
        group_id: "g".into(),
        checkpoint_sequence: 1,
        at_s,
        asset_statuses: BTreeMap::new(),
        inventory: BTreeMap::new(),
        completed_tasks: vec!["A".into()],
        unfinished_tasks: vec!["B".into()],
        selected_resources: BTreeMap::new(),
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
        completed_planning_base: BTreeMap::new(),
        source_environment: String::new(),
        state_hash: String::new(),
        predecessor_hash: "prev".into(),
    };
    cp.state_hash = cp.compute_state_hash();
    cp
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "/tmp/poie-checkpoint".into());
    let mode = std::env::args().nth(2).unwrap_or_else(|| "ready".into());
    let at_s = std::env::args().nth(3).and_then(|value| value.parse::<f64>().ok()).unwrap_or(100.0);
    let cp = checkpoint(at_s);
    match mode.as_str() {
        "ready" => {
            save(&dir, &cp).unwrap();
        }
        "tmp" => {
            let snapshot = FullCheckpointSnapshot::from_checkpoint(&cp);
            let tmp = std::path::Path::new(&dir).join("full-checkpoint.json.tmp");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(tmp, serde_json::to_string(&snapshot).unwrap()).unwrap();
        }
        _ => panic!("unknown mode"),
    }
    std::thread::sleep(std::time::Duration::from_secs(60));
}
