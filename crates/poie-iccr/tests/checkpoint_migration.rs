// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::checkpoint_compat::{migrate_checkpoint_envelope, CURRENT_CHECKPOINT_SCHEMA, LEGACY_CHECKPOINT_SCHEMA};
use poie_iccr::model::{Hypergraph, Quantity, Recipe};
use poie_iccr::model_graph::graph_from_model;
use poie_ontology::model::{
    AssetStatus, FlowDoc, LotDoc, LotQuality, Model, ModelDoc, ProcessDoc, ResourceDoc, Verification, MODEL_SCHEMA,
};
use poie_viability::engine::{
    load_checkpoint, run_engine_with_repair_group_to_checkpoint, save_checkpoint, verify_checkpoint_file,
    EngineOptions, EngineTermination, ExplicitRepairGroup, ExplicitRepairTask, RepairLifecycleMode,
};
use std::collections::{BTreeMap, BTreeSet};

fn scenario() -> (Model, ExplicitRepairGroup, EngineOptions<'static>) {
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "marker".into()]),
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes: vec![Recipe {
            id: "make-marker".into(),
            inputs: vec![Quantity { resource: "ore".into(), amount: 1.0 }],
            outputs: vec![Quantity { resource: "marker".into(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 10.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        }],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    // Convert through the canonical model path used by user networks.
    let mut doc = ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "migration".into(),
        description: String::new(),
        resources: vec![
            ResourceDoc {
                id: "ore".into(),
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
        assets: vec![poie_ontology::model::AssetDoc {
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
            resource: "ore".into(),
            quantity: "4 item".into(),
            quality: LotQuality::Accepted,
            location: None,
            evidence: None,
        }],
        processes: vec![ProcessDoc {
            id: "make-marker".into(),
            description: String::new(),
            inputs: vec![FlowDoc { resource: "ore".into(), quantity: "1 item".into() }],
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
        }],
        services: vec![],
        asset_health: vec![],
        process_wear: vec![],
        process_repairs: vec![],
        process_scraps: vec![],
        native_semantics: true,
        capability_authorizations: vec![],
    };
    let model = Model::from_doc(doc.clone()).expect("model");
    let _ = &graph;
    let tasks = (0..2)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "make-marker".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "migration".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![poie_viability::survival::FailureEvent { at_s: 5.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let _ = (graph_from_model, &mut doc);
    (model, group, options)
}

#[test]
fn legacy_v11_envelope_migrates_to_v12_with_same_commitment() {
    let (model, group, options) = scenario();
    let (outcome, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "migration-exec").expect("checkpoint");
    assert!(matches!(outcome.termination, EngineTermination::Blocked(_)));
    let checkpoint = checkpoint.expect("checkpoint");
    let trusted: BTreeSet<String> = BTreeSet::from([checkpoint.compute_state_hash()]);
    let dir = std::env::temp_dir();
    let current_path = dir.join(format!("iccr2-current-{}.json", std::process::id()));
    let legacy_path = dir.join(format!("iccr2-legacy-{}.json", std::process::id()));
    let migrated_path = dir.join(format!("iccr2-migrated-{}.json", std::process::id()));
    save_checkpoint(&current_path, &checkpoint).expect("save current");

    let mut legacy: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&current_path).expect("read")).expect("json");
    legacy["schema"] = serde_json::Value::String(LEGACY_CHECKPOINT_SCHEMA.to_string());
    std::fs::write(&legacy_path, serde_json::to_vec(&legacy).expect("serialize")).expect("write legacy");
    // Current loader rejects the legacy envelope before migration.
    assert!(load_checkpoint(&legacy_path, "migration-exec", &trusted).is_err());

    let migrated =
        migrate_checkpoint_envelope(&String::from_utf8(std::fs::read(&legacy_path).expect("read")).expect("utf8"))
            .expect("migrate");
    let migrated_value: serde_json::Value = serde_json::from_str(&migrated).expect("json");
    assert_eq!(migrated_value["schema"], CURRENT_CHECKPOINT_SCHEMA);
    std::fs::write(&migrated_path, migrated).expect("write migrated");
    verify_checkpoint_file(&migrated_path, &trusted).expect("verified migrated");
    let loaded = load_checkpoint(&migrated_path, "migration-exec", &trusted).expect("load migrated");
    assert_eq!(loaded.compute_state_hash(), checkpoint.compute_state_hash());
    assert_eq!(loaded.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    let _ = std::fs::remove_file(&current_path);
    let _ = std::fs::remove_file(&legacy_path);
    let _ = std::fs::remove_file(&migrated_path);
}

#[test]
fn unknown_checkpoint_schema_is_rejected() {
    assert!(migrate_checkpoint_envelope(r#"{"schema":"poie.repair-checkpoint-file/v9","checkpoint":{}}"#).is_err());
}

#[test]
fn historical_phase21r_payload_migrates_into_verified_v12_checkpoint() {
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/phase21r/external/checkpoint.json");
    let raw = std::fs::read_to_string(&fixture).expect("fixture");
    let checkpoint = poie_iccr::legacy_research_checkpoint::migrate_phase21r_checkpoint(&raw).expect("migrate");
    assert_eq!(checkpoint.at_s, 9000.0);
    assert_eq!(checkpoint.completed_tasks.len(), 1);
    assert_eq!(checkpoint.unfinished_tasks.len(), 1);
    assert_eq!(checkpoint.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    assert_eq!(checkpoint.inventory.get("legacy-inventory-total"), Some(&1.0));
    assert_eq!(checkpoint.restoration_target, "a-lathe");
    assert!(checkpoint.source_environment.contains("9c8087f2d722ab30"));

    let trusted: BTreeSet<String> = BTreeSet::from([checkpoint.compute_state_hash()]);
    let path = std::env::temp_dir().join(format!("iccr2-phase21r-migrated-{}.json", std::process::id()));
    save_checkpoint(&path, &checkpoint).expect("save");
    verify_checkpoint_file(&path, &trusted).expect("verified");
    let loaded = load_checkpoint(&path, "legacy-phase21r", &trusted).expect("load");
    assert_eq!(loaded.compute_state_hash(), checkpoint.compute_state_hash());
    assert_eq!(loaded.at_s, 9000.0);
    assert_eq!(loaded.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    let _ = std::fs::remove_file(&path);
}
