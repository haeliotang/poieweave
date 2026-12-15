// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 1: child process that persists a crash checkpoint and stays
//! alive until killed by the parent test.
use poie_ontology::model::{
    AssetDoc, AssetStatus, FlowDoc, Model, ModelDoc, ProcessDoc, ResourceDoc, Verification, MODEL_SCHEMA,
};
use poie_viability::engine::{
    run_engine_with_repair_group_to_checkpoint, save_checkpoint, EngineOptions, ExplicitRepairGroup,
    ExplicitRepairTask, RepairLifecycleMode,
};
use std::collections::BTreeMap;

fn main() {
    let path = std::env::args().nth(1).expect("checkpoint path");
    let execution_id = std::env::args().nth(2).unwrap_or_else(|| "kill-child".to_string());
    let failure_asset = std::env::args().nth(3).unwrap_or_else(|| "robot-m1".to_string());
    let resources = vec![
        ResourceDoc {
            id: "ore".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: poie_ontology::model::LotQuality::Accepted,
        },
        ResourceDoc {
            id: "marker".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: poie_ontology::model::LotQuality::Accepted,
        },
        ResourceDoc {
            id: "robot-m1".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: poie_ontology::model::LotQuality::Accepted,
        },
    ];
    let assets = vec![
        AssetDoc {
            id: "machine-1".into(),
            kind: "machine".into(),
            status: AssetStatus::Available,
            status_evidence: None,
            requires: vec![],
            requires_any: vec![],
            provides: vec!["make".into()],
            capability_verification: BTreeMap::from([("make".to_string(), Verification::Verified)]),
            degraded: None,
            description: String::new(),
            capacity: 1,
        },
        AssetDoc {
            id: "robot-m1".into(),
            kind: "robot".into(),
            status: AssetStatus::Available,
            status_evidence: None,
            requires: vec![],
            requires_any: vec![],
            provides: vec![],
            capability_verification: BTreeMap::new(),
            degraded: None,
            description: String::new(),
            capacity: 1,
        },
        AssetDoc {
            id: "robot-m2".into(),
            kind: "robot".into(),
            status: AssetStatus::Available,
            status_evidence: None,
            requires: vec![],
            requires_any: vec![],
            provides: vec![],
            capability_verification: BTreeMap::new(),
            degraded: None,
            description: String::new(),
            capacity: 1,
        },
    ];
    let processes = (0..2)
        .map(|index| ProcessDoc {
            id: format!("p{index}"),
            description: String::new(),
            inputs: vec![FlowDoc { resource: "ore".into(), quantity: "1 item".into() }],
            outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
            occupies: vec!["machine-1".into(), "robot-m1".into()],
            capacity_required: 1,
            accepted_qualities: vec![],
            requires_capabilities: vec!["make".into()],
            restores: vec![],
            creates_assets: vec![],
            commissions: vec![],
            duration: Some("10 s".into()),
            verification: Verification::Demonstrated,
            asset_mass_change: None,
            mass_tolerance: None,
            process_yield: None,
        })
        .collect();
    let doc = ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "kill-child".into(),
        description: String::new(),
        resources,
        assets,
        lots: vec![poie_ontology::model::LotDoc {
            id: "lot0".into(),
            resource: "ore".into(),
            quantity: "10 item".into(),
            quality: poie_ontology::model::LotQuality::Accepted,
            location: None,
            evidence: None,
        }],
        processes,
        services: vec![],
        asset_health: vec![],
        process_wear: vec![],
        process_repairs: vec![],
        process_scraps: vec![],
        native_semantics: true,
        capability_authorizations: vec![],
    };
    let model = Model::from_doc(doc).expect("model");
    let tasks = (0..2)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: format!("p{index}"),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "kill-child".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![poie_viability::survival::FailureEvent { at_s: 5.0, asset: failure_asset.clone() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, &execution_id).expect("run");
    let checkpoint = checkpoint.expect("checkpoint");
    save_checkpoint(std::path::Path::new(&path), &checkpoint).expect("save");
    println!("checkpoint-ready");
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
