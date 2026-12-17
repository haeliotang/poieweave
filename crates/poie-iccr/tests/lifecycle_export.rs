// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::lifecycle_audit::audit_lifecycle;
use poie_iccr::lifecycle_export::lifecycle_events_from_native;
use poie_iccr::model::{Hypergraph, Quantity, Recipe};
use poie_ontology::model::{
    AssetDoc, AssetStatus, CapabilityAuthorizationDoc, CreatesAssetDoc, FlowDoc, LotDoc, LotQuality, Model, ModelDoc,
    ProcessDoc, ResourceDoc, Verification, MODEL_SCHEMA,
};
use poie_viability::engine::{
    run_engine_with_repair_group_native, EngineOptions, EngineTermination, ExplicitRepairGroup, ExplicitRepairTask,
    RepairLifecycleMode,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn native_commissioning_export_audits_as_valid_lifecycle() {
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "marker".into()]),
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes: vec![
            Recipe {
                id: "make-press".into(),
                inputs: vec![Quantity { resource: "steel".into(), amount: 1.0 }],
                outputs: vec![Quantity { resource: "marker".into(), amount: 1.0 }],
                outputs_equipment: vec![],
                requires_capabilities: BTreeSet::new(),
                requires_equipment: vec![],
                duration_s: 10.0,
                energy_j: 0.0,
                waste: vec![],
                verified: true,
            },
            Recipe {
                id: "commission-press".into(),
                inputs: vec![],
                outputs: vec![Quantity { resource: "marker".into(), amount: 1.0 }],
                outputs_equipment: vec![],
                requires_capabilities: BTreeSet::new(),
                requires_equipment: vec![],
                duration_s: 10.0,
                energy_j: 0.0,
                waste: vec![],
                verified: true,
            },
        ],
        initial_inventory: BTreeMap::from([("steel".into(), 2.0)]),
    };
    let _ = &graph;
    let processes = vec![
        ProcessDoc {
            id: "make-press".into(),
            description: String::new(),
            inputs: vec![FlowDoc { resource: "steel".into(), quantity: "1 item".into() }],
            outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
            occupies: vec!["robot-m1".into()],
            capacity_required: 1,
            accepted_qualities: vec![],
            requires_capabilities: vec![],
            restores: vec![],
            creates_assets: vec![CreatesAssetDoc {
                kind: "press".into(),
                count: 1,
                provides: vec!["stamp".into()],
                capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
                status_evidence: Some("commission-test".into()),
                verified_on_completion: false,
            }],
            commissions: vec![],
            duration: Some("10 s".into()),
            verification: Verification::Demonstrated,
            asset_mass_change: None,
            mass_tolerance: None,
            process_yield: None,
        },
        ProcessDoc {
            id: "commission-press".into(),
            description: String::new(),
            inputs: vec![],
            outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
            occupies: vec!["robot-m1".into()],
            capacity_required: 1,
            accepted_qualities: vec![],
            requires_capabilities: vec![],
            restores: vec![],
            creates_assets: vec![],
            commissions: vec!["press".into()],
            duration: Some("10 s".into()),
            verification: Verification::Demonstrated,
            asset_mass_change: None,
            mass_tolerance: None,
            process_yield: None,
        },
    ];
    let doc = ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "lifecycle-export".into(),
        description: String::new(),
        resources: vec![
            ResourceDoc {
                id: "steel".into(),
                unit: "item".into(),
                mass_per_unit: None,
                description: String::new(),
                quality: LotQuality::Accepted,
            },
            ResourceDoc {
                id: "marker".into(),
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
        ],
        assets: vec![AssetDoc {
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
        }],
        lots: vec![LotDoc {
            id: "lot0".into(),
            resource: "steel".into(),
            quantity: "2 item".into(),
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
        capability_authorizations: Vec::<CapabilityAuthorizationDoc>::new(),
    };
    let model = Model::from_doc(doc).expect("model");
    let tasks: Vec<ExplicitRepairTask> = ["make-press", "commission-press"]
        .iter()
        .enumerate()
        .map(|(index, process)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: process.to_string(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "lifecycle-export".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
    assert!(matches!(native.outcome.termination, EngineTermination::CompletedHorizon));
    assert_eq!(native.created_assets.len(), 1);
    assert_eq!(native.commissioned_assets.len(), 1);
    let events = lifecycle_events_from_native(&native);
    let kinds: Vec<String> = events.iter().map(|event| format!("{:?}", event.kind)).collect();
    assert!(kinds.iter().any(|kind| kind.starts_with("Created")), "{kinds:?}");
    assert!(kinds.iter().any(|kind| kind == "Commissioned"), "{kinds:?}");
    assert!(kinds.iter().any(|kind| kind == "CapabilityGained(\"stamp\")"), "{kinds:?}");
    let report = audit_lifecycle(&events).expect("exported lifecycle must audit cleanly");
    assert_eq!(report.assets, 1);
    assert_eq!(report.commissioned, 1);
}

#[test]
fn scrap_process_is_exported_as_failed_then_scrapped() {
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "marker".into(), "part".into()]),
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes: vec![
            Recipe {
                id: "scrap-press".into(),
                inputs: vec![],
                outputs: vec![Quantity { resource: "marker".into(), amount: 1.0 }],
                outputs_equipment: vec![],
                requires_capabilities: BTreeSet::new(),
                requires_equipment: vec![],
                duration_s: 10.0,
                energy_j: 0.0,
                waste: vec![],
                verified: true,
            },
            Recipe {
                id: "make-part".into(),
                inputs: vec![Quantity { resource: "steel".into(), amount: 1.0 }],
                outputs: vec![Quantity { resource: "part".into(), amount: 1.0 }],
                outputs_equipment: vec![],
                requires_capabilities: BTreeSet::new(),
                requires_equipment: vec![],
                duration_s: 10.0,
                energy_j: 0.0,
                waste: vec![],
                verified: true,
            },
        ],
        initial_inventory: BTreeMap::new(),
    };
    let _ = &graph;
    let doc = ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "lifecycle-scrap-export".into(),
        description: String::new(),
        resources: vec![
            ResourceDoc {
                id: "steel".into(),
                unit: "item".into(),
                mass_per_unit: None,
                description: String::new(),
                quality: LotQuality::Accepted,
            },
            ResourceDoc {
                id: "marker".into(),
                unit: "item".into(),
                mass_per_unit: None,
                description: String::new(),
                quality: LotQuality::Accepted,
            },
            ResourceDoc {
                id: "part".into(),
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
        ],
        assets: vec![
            AssetDoc {
                id: "bootstrap".into(),
                kind: "press".into(),
                status: AssetStatus::Failed,
                status_evidence: Some("pre-failed".into()),
                requires: vec![],
                requires_any: vec![],
                provides: vec!["stamp".into()],
                capability_verification: BTreeMap::new(),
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
        ],
        lots: vec![],
        processes: vec![
            ProcessDoc {
                id: "scrap-press".into(),
                description: String::new(),
                inputs: vec![],
                outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
                occupies: vec!["robot-m1".into()],
                capacity_required: 1,
                accepted_qualities: vec![],
                requires_capabilities: vec![],
                restores: vec![],
                creates_assets: vec![],
                commissions: vec![],
                duration: Some("10 s".into()),
                verification: Verification::Demonstrated,
                asset_mass_change: None,
                mass_tolerance: None,
                process_yield: None,
            },
            ProcessDoc {
                id: "make-part".into(),
                description: String::new(),
                inputs: vec![FlowDoc { resource: "steel".into(), quantity: "1 item".into() }],
                outputs: vec![FlowDoc { resource: "part".into(), quantity: "1 item".into() }],
                occupies: vec!["robot-m1".into()],
                capacity_required: 1,
                accepted_qualities: vec![],
                requires_capabilities: vec![],
                restores: vec![],
                creates_assets: vec![],
                commissions: vec![],
                duration: Some("10 s".into()),
                verification: Verification::Demonstrated,
                asset_mass_change: None,
                mass_tolerance: None,
                process_yield: None,
            },
        ],
        services: vec![],
        asset_health: vec![],
        process_wear: vec![],
        process_repairs: vec![],
        process_scraps: vec![poie_ontology::model::ProcessScrapDoc {
            process: "scrap-press".into(),
            kind: "press".into(),
            recovered: vec![FlowDoc { resource: "steel".into(), quantity: "1 item".into() }],
        }],
        native_semantics: true,
        capability_authorizations: Vec::<CapabilityAuthorizationDoc>::new(),
    };
    let model = Model::from_doc(doc).expect("model");
    let tasks: Vec<ExplicitRepairTask> = ["scrap-press", "make-part"]
        .iter()
        .enumerate()
        .map(|(index, process)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: process.to_string(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "lifecycle-scrap-export".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
    assert!(matches!(native.outcome.termination, EngineTermination::CompletedHorizon));
    // Outcome-only export (no model scrap metadata) must distinguish scrap.
    let outcome_only = poie_iccr::lifecycle_export::lifecycle_events_from_native(&native);
    let outcome_kinds: Vec<String> = outcome_only.iter().map(|event| format!("{:?}", event.kind)).collect();
    assert!(outcome_kinds.iter().any(|kind| kind == "Scrapped"), "{outcome_kinds:?}");
    let events = poie_iccr::lifecycle_export::lifecycle_events_with_scraps(&native, &model);
    let kinds: Vec<String> = events.iter().map(|event| format!("{:?}", event.kind)).collect();
    assert!(kinds.iter().any(|kind| kind == "Failed"), "{kinds:?}");
    assert!(kinds.iter().any(|kind| kind == "Scrapped"), "{kinds:?}");
    let report = audit_lifecycle(&events).expect("scrap lifecycle audits cleanly");
    assert_eq!(report.scrapped, 1);
    assert_eq!(report.assets, 1);
}
