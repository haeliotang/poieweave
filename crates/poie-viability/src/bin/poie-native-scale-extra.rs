// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-II Gate 8 creation-heavy and long-run scale diagnostics.
use poie_ontology::model::{
    AssetDoc, AssetStatus, CreatesAssetDoc, FlowDoc, LotDoc, LotQuality, Model, ModelDoc, ProcessDoc, ResourceDoc,
    Verification, MODEL_SCHEMA,
};
use poie_viability::engine::{
    run_engine_with_repair_group_native, EngineOptions, ExplicitRepairGroup, ExplicitRepairTask, RepairLifecycleMode,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Serialize)]
struct ExtraPoint {
    kind: &'static str,
    size: usize,
    completed: bool,
    elapsed_ms: f64,
    created: usize,
}

fn options() -> EngineOptions<'static> {
    EngineOptions {
        services: vec![],
        horizon_s: 3_600_000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    }
}

fn robot_assets() -> Vec<AssetDoc> {
    vec![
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
    ]
}

fn doc_creation(nodes: usize) -> ModelDoc {
    let mut processes = Vec::new();
    for index in 0..nodes {
        processes.push(ProcessDoc {
            id: format!("make-{index}"),
            description: String::new(),
            inputs: vec![],
            outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
            occupies: vec!["machine-1".into(), "robot-m1".into()],
            capacity_required: 1,
            accepted_qualities: vec![],
            requires_capabilities: vec!["make".into()],
            restores: vec![],
            creates_assets: vec![CreatesAssetDoc {
                kind: "press".into(),
                count: 1,
                provides: vec!["stamp".into()],
                capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
                status_evidence: Some("scale-create".into()),
                verified_on_completion: true,
            }],
            commissions: vec![],
            duration: Some("1 s".into()),
            verification: Verification::Demonstrated,
            asset_mass_change: None,
            mass_tolerance: None,
            process_yield: None,
        });
    }
    ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: format!("creation-scale-{nodes}"),
        description: String::new(),
        resources: vec![
            ResourceDoc {
                id: "marker".into(),
                unit: "item".into(),
                mass_per_unit: None,
                description: String::new(),
                quality: LotQuality::Accepted,
            },
            ResourceDoc {
                id: "ore".into(),
                unit: "item".into(),
                mass_per_unit: None,
                description: String::new(),
                quality: LotQuality::Accepted,
            },
        ],
        assets: robot_assets(),
        lots: vec![],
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

fn doc_long_run(cycles: usize) -> ModelDoc {
    let processes = (0..4)
        .map(|index| ProcessDoc {
            id: format!("p{index}"),
            description: String::new(),
            inputs: vec![FlowDoc { resource: "ore".into(), quantity: "1 item".into() }],
            outputs: vec![FlowDoc { resource: format!("r{index}"), quantity: "1 item".into() }],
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
        })
        .collect();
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
    for index in 0..4 {
        resources.push(ResourceDoc {
            id: format!("r{index}"),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        });
    }
    ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: format!("long-run-scale-{cycles}"),
        description: String::new(),
        resources,
        assets: robot_assets(),
        lots: vec![LotDoc {
            id: "lot0".into(),
            resource: "ore".into(),
            quantity: "100000 item".into(),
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

fn measure(doc: ModelDoc, tasks: Vec<ExplicitRepairTask>, kind: &'static str, size: usize) -> ExtraPoint {
    let model = Model::from_doc(doc).expect("model");
    let group = ExplicitRepairGroup {
        group_id: format!("{kind}-{size}"),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let start = Instant::now();
    let native = run_engine_with_repair_group_native(&model, &options(), &group).expect("run");
    ExtraPoint {
        kind,
        size,
        completed: matches!(native.outcome.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        created: native.created_assets.len(),
    }
}

fn creation_tasks(nodes: usize) -> Vec<ExplicitRepairTask> {
    (0..nodes)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: format!("make-{index}"),
            duration_s: 1.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect()
}

fn long_run_tasks(cycles: usize) -> Vec<ExplicitRepairTask> {
    (0..cycles * 4)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: format!("p{}", index % 4),
            duration_s: 1.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect()
}

fn main() {
    let creation_nodes: Vec<usize> = std::env::var("POIE_CREATION_NODES")
        .ok()
        .map(|value| value.split(',').filter_map(|part| part.trim().parse::<usize>().ok()).collect())
        .filter(|nodes: &Vec<usize>| !nodes.is_empty())
        .unwrap_or_else(|| vec![16, 64, 128]);
    let creation: Vec<ExtraPoint> = creation_nodes
        .iter()
        .map(|nodes| measure(doc_creation(*nodes), creation_tasks(*nodes), "creation", *nodes))
        .collect();
    let long_run: Vec<ExtraPoint> = [16usize, 64, 128]
        .iter()
        .map(|cycles| measure(doc_long_run(*cycles), long_run_tasks(*cycles), "long_run", *cycles))
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({"creation": creation, "long_run": long_run})).unwrap()
    );
}
