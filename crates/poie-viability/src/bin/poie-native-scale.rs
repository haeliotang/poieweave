// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8 native execution scale diagnostic.
use poie_ontology::model::{
    AssetDoc, AssetStatus, FlowDoc, LotDoc, LotQuality, Model, ModelDoc, ProcessDoc, ResourceDoc, Verification,
    MODEL_SCHEMA,
};
use poie_viability::engine::{
    run_engine_with_repair_group_native, EngineOptions, ExplicitRepairGroup, ExplicitRepairTask, RepairLifecycleMode,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Serialize)]
struct Point {
    nodes: usize,
    completed: bool,
    elapsed_ms: f64,
    termination: String,
    created: usize,
}

fn doc(nodes: usize) -> ModelDoc {
    let mut resources = vec![
        ResourceDoc {
            id: "ore".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        },
        ResourceDoc {
            id: "robot-m1".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        },
    ];
    let mut processes = Vec::new();
    for index in 0..nodes {
        let input = if index == 0 { "ore".to_string() } else { format!("r{}", index - 1) };
        let output = format!("r{index}");
        resources.push(ResourceDoc {
            id: output.clone(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        });
        processes.push(ProcessDoc {
            id: format!("p{index}"),
            description: String::new(),
            inputs: vec![FlowDoc { resource: input, quantity: "1 item".into() }],
            outputs: vec![FlowDoc { resource: output, quantity: "1 item".into() }],
            occupies: vec!["machine-1".into(), "robot-m1".into()],
            capacity_required: 1,
            accepted_qualities: vec![],
            requires_capabilities: vec!["make".into()],
            restores: vec![],
            creates_assets: vec![],
            commissions: vec![],
            duration: Some("1 s".into()),
            verification: Verification::Demonstrated,
            asset_mass_change: None,
            mass_tolerance: None,
            process_yield: None,
        });
    }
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
    ];
    ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: format!("native-scale-{nodes}"),
        description: String::new(),
        resources,
        assets,
        lots: vec![LotDoc {
            id: "lot0".into(),
            resource: "ore".into(),
            quantity: "1 item".into(),
            quality: LotQuality::Accepted,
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
    }
}

fn measure(nodes: usize) -> Point {
    let model = Model::from_doc(doc(nodes)).expect("model");
    let tasks: Vec<ExplicitRepairTask> = (0..nodes)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: format!("p{index}"),
            duration_s: 1.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: format!("native-scale-{nodes}"),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: nodes as f64 * 10.0 + 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let start = Instant::now();
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
    Point {
        nodes,
        completed: matches!(native.outcome.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        termination: format!("{:?}", native.outcome.termination),
        created: native.created_assets.len(),
    }
}

fn main() {
    let points: Vec<Point> = [16usize, 64, 256, 1024].iter().map(|nodes| measure(*nodes)).collect();
    println!("{}", serde_json::to_string_pretty(&points).unwrap());
}
