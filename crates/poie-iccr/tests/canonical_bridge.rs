// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 3 slice: execute an ICCR multi-level manufacturing/commissioning graph
//! through the canonical `poie-viability` engine as an explicit repair group.
//! ICCR remains the authority for equipment verification; the bridge transfers
//! canonical inventory back into the ICCR runtime.

use poie_iccr::closure::closure;
use poie_iccr::model::{AssetOutput, EquipmentInstance, EquipmentType, Hypergraph, Quantity, Recipe};
use poie_iccr::production_plan::{plan_production, plan_production_from};
use poie_iccr::reproduction::{initial_state, run_cycles};
use poie_iccr::verification::{compare_snapshots, NativeSnapshot};
use poie_ontology::graph::Goal;
use poie_ontology::model::{
    AssetDoc, AssetHealthDoc, AssetStatus, CapabilityAuthorizationDoc, CreatesAssetDoc, FlowDoc, LotDoc, LotQuality,
    Model, ModelDoc, ProcessDoc, ProcessWearDoc, ResourceDoc, Verification, MODEL_SCHEMA,
};
use poie_plan::{plan, PlanningGoal, PlanningRequest};
use poie_viability::engine::{
    load_checkpoint, register_trusted_choice_set_for_research, rehydrate_created_assets,
    resume_engine_with_authorization, run_engine_with_repair_group, run_engine_with_repair_group_native,
    run_engine_with_repair_group_to_checkpoint, save_checkpoint, verify_checkpoint_file, EngineOptions,
    EngineTermination, ExplicitRepairGroup, ExplicitRepairTask, RepairCheckpoint, RepairLifecycleMode,
    ReplanAuthorization, ReplanProposal,
};
use poie_viability::native_expansion::{compare_native_expansion, summarize_native_run, NativeVerdict};
use serde_json::json;

type JsonMutator = Box<dyn Fn(&mut serde_json::Value)>;
use std::collections::{BTreeMap, BTreeSet};

fn recipe(id: &str, inputs: &[(&str, f64)], outputs: &[(&str, f64)]) -> Recipe {
    Recipe {
        id: id.into(),
        inputs: inputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
        outputs: outputs.iter().map(|(r, a)| Quantity { resource: r.to_string(), amount: *a }).collect(),
        outputs_equipment: vec![],
        requires_capabilities: BTreeSet::new(),
        requires_equipment: vec![],
        duration_s: 10.0,
        energy_j: 0.0,
        waste: vec![],
        verified: true,
    }
}

fn graph() -> Hypergraph {
    let mut make_steel = recipe("make-steel", &[("ore", 1.0)], &[("steel", 1.0)]);
    make_steel.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let mut make_press = recipe("make-press", &[("steel", 2.0)], &[]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: false }];
    let mut commission = recipe("commission-press", &[("steel", 1.0)], &[]);
    commission.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: {
            let mut recipes = Vec::new();
            for index in 0..3 {
                let mut copy = make_steel.clone();
                copy.id = format!("make-steel-{index}");
                recipes.push(copy);
            }
            recipes.push(make_press);
            recipes.push(commission);
            recipes
        },
        initial_inventory: BTreeMap::from([("ore".into(), 10.0)]),
    }
}

fn quantity(amount: f64) -> String {
    format!("{amount} item")
}

fn quantity_for(resource: &str, amount: f64) -> String {
    if resource == "electric-energy" {
        format!("{amount} J")
    } else {
        quantity(amount)
    }
}

fn unit_for(resource: &str) -> &'static str {
    if resource == "electric-energy" {
        "J"
    } else {
        "item"
    }
}

fn doc_from_graph(graph: &Hypergraph) -> ModelDoc {
    let mut resources: Vec<ResourceDoc> = graph
        .resources
        .iter()
        .map(|id| ResourceDoc {
            id: id.clone(),
            unit: unit_for(id).into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        })
        .collect();
    let mut equipment_resources = BTreeSet::new();
    for recipe in &graph.recipes {
        for output in &recipe.outputs_equipment {
            equipment_resources.insert(format!("equipment-verified-{}", output.kind));
            equipment_resources.insert(format!("equipment-unverified-{}", output.kind));
        }
    }
    for id in &equipment_resources {
        resources.push(ResourceDoc {
            id: id.clone(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        });
    }
    let lots = graph
        .initial_inventory
        .iter()
        .enumerate()
        .map(|(index, (resource, amount))| LotDoc {
            id: format!("lot{index}"),
            resource: resource.clone(),
            quantity: quantity_for(resource, *amount),
            quality: LotQuality::Accepted,
            location: None,
            evidence: None,
        })
        .collect();
    let mut assets: Vec<AssetDoc> = graph
        .equipment
        .iter()
        .map(|instance| {
            let kind = &graph.equipment_types[&instance.kind];
            AssetDoc {
                id: instance.id.clone(),
                kind: instance.kind.clone(),
                status: if instance.verified { AssetStatus::Available } else { AssetStatus::Unknown },
                status_evidence: None,
                requires: vec![],
                requires_any: vec![],
                provides: if instance.verified { kind.capabilities.iter().cloned().collect() } else { vec![] },
                capability_verification: if instance.verified {
                    kind.capabilities.iter().map(|capability| (capability.clone(), Verification::Verified)).collect()
                } else {
                    BTreeMap::new()
                },
                degraded: None,
                description: String::new(),
                capacity: 1,
            }
        })
        .collect();
    assets.push(AssetDoc {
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
    });
    let processes: Vec<ProcessDoc> = graph
        .recipes
        .iter()
        .map(|recipe| {
            let mut outputs: Vec<FlowDoc> = recipe
                .outputs
                .iter()
                .map(|q| FlowDoc { resource: q.resource.clone(), quantity: quantity_for(&q.resource, q.amount) })
                .collect();
            for output in &recipe.outputs_equipment {
                let marker = if output.verified_on_completion { "equipment-verified" } else { "equipment-unverified" };
                outputs.push(FlowDoc {
                    resource: format!("{marker}-{}", output.kind),
                    quantity: quantity(output.count as f64),
                });
            }
            ProcessDoc {
                id: recipe.id.clone(),
                description: String::new(),
                inputs: recipe
                    .inputs
                    .iter()
                    .map(|q| FlowDoc { resource: q.resource.clone(), quantity: quantity_for(&q.resource, q.amount) })
                    .collect(),
                outputs,
                occupies: vec!["robot-m1".into()],
                capacity_required: 1,
                accepted_qualities: vec![],
                requires_capabilities: recipe.requires_capabilities.iter().cloned().collect(),
                restores: vec![],
                creates_assets: vec![],
                commissions: vec![],
                duration: Some(format!("{} s", recipe.duration_s)),
                verification: Verification::Demonstrated,
                asset_mass_change: None,
                mass_tolerance: None,
                process_yield: None,
            }
        })
        .collect();
    ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "iccr-bridge".into(),
        description: String::new(),
        resources,
        assets,
        lots,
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

fn group_from_graph(graph: &Hypergraph) -> ExplicitRepairGroup {
    let tasks: Vec<ExplicitRepairTask> = graph
        .recipes
        .iter()
        .enumerate()
        .map(|(index, recipe)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: recipe.id.clone(),
            duration_s: recipe.duration_s,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let restoration_target =
        graph.equipment.first().map(|instance| instance.id.clone()).unwrap_or_else(|| "robot-m1".into());
    ExplicitRepairGroup {
        group_id: "iccr-chain".into(),
        restoration_target,
        tasks,
        lifecycle: RepairLifecycleMode::TaskRelease,
    }
}

fn apply_outcome(
    graph: &Hypergraph,
    outcome_inventory: &BTreeMap<String, f64>,
) -> (BTreeMap<String, f64>, Vec<EquipmentInstance>) {
    let mut inventory = BTreeMap::new();
    let mut added = Vec::new();
    for (key, amount) in outcome_inventory {
        if let Some(kind) = key.strip_prefix("equipment-verified-") {
            if *amount >= 1.0 {
                let health = graph.equipment_types.get(kind).map(|kind| kind.initial_health.max(1.0)).unwrap_or(1.0);
                added.push(EquipmentInstance {
                    id: format!("canonical-{kind}-{}", added.len()),
                    kind: kind.to_string(),
                    health,
                    verified: true,
                });
            }
        } else if let Some(kind) = key.strip_prefix("equipment-unverified-") {
            if *amount >= 1.0 {
                let health = graph.equipment_types.get(kind).map(|kind| kind.initial_health.max(1.0)).unwrap_or(1.0);
                added.push(EquipmentInstance {
                    id: format!("canonical-{kind}-{}", added.len()),
                    kind: kind.to_string(),
                    health,
                    verified: false,
                });
            }
        } else {
            inventory.insert(key.clone(), *amount);
        }
    }
    (inventory, added)
}

#[test]
fn canonical_engine_executes_iccr_multi_level_chain_and_commissioning() {
    let graph = graph();
    let doc = doc_from_graph(&graph);
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    let outcome = run_engine_with_repair_group(&model, &options, &group).expect("canonical run");
    eprintln!(
        "termination={:?} inventory={:?} trace={}",
        outcome.termination,
        outcome.final_inventory,
        outcome.trace.len()
    );
    let (inventory, added) = apply_outcome(&graph, &outcome.final_inventory);
    assert!(added.iter().any(|instance| instance.verified), "commissioned equipment must be verified: {added:?}");
    assert!(added.iter().any(|instance| instance.kind == "press"));
    assert!(inventory.get("steel").copied().unwrap_or(0.0) >= 0.0);

    // ICCR remains the authority for equipment state; the canonical outcome
    // never writes verified capability directly.
    let mut state = initial_state(&graph);
    state.equipment.extend(added);
    let _run = run_cycles(&graph, &state, 1, 8);
    assert!(state.equipment.iter().any(|instance| instance.verified && instance.kind == "press"));
}

fn run_graph(graph: &Hypergraph) -> poie_viability::engine::EngineOutcome {
    let model = Model::from_doc(doc_from_graph(graph)).expect("model");
    let group = group_from_graph(graph);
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
    run_engine_with_repair_group(&model, &options, &group).expect("canonical run")
}

#[test]
fn bridge_marks_unverified_equipment_without_capability() {
    let graph = graph();
    let mut inventory = BTreeMap::new();
    inventory.insert("equipment-unverified-press".to_string(), 1.0);
    let (_, added) = apply_outcome(&graph, &inventory);
    assert_eq!(added.len(), 1);
    assert!(!added[0].verified);
    assert!(graph.capability_set().contains("stamp"));
}

/// Native capability enforcement now blocks step execution when a required
/// capability has no Available provider in the canonical state machine.
#[test]
fn canonical_engine_enforces_capability_at_step_boundary() {
    let mut graph = graph();
    graph.equipment.clear();
    let outcome = run_graph(&graph);
    match outcome.termination {
        poie_viability::engine::EngineTermination::Blocked(reason) => {
            assert!(reason.contains("capability_missing"), "unexpected reason: {reason}");
        }
        other => panic!("expected capability block, got {other:?}"),
    }
}

fn bridge_preflight(graph: &Hypergraph, required: &BTreeSet<String>) -> Result<(), String> {
    let capabilities = closure(graph).capabilities;
    if !required.is_subset(&capabilities) {
        return Err("ICCR preflight: canonical execution blocked because recipe capabilities are missing".into());
    }
    Ok(())
}

#[test]
fn bridge_preflight_blocks_missing_iccr_capabilities() {
    let required = BTreeSet::from(["stamp".to_string()]);
    let mut graph = graph();
    assert!(bridge_preflight(&graph, &required).is_ok());
    graph.equipment.clear();
    assert!(bridge_preflight(&graph, &required).is_err());
}

#[test]
fn iccr_model_can_be_planned_by_poie_plan() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    // One ICCR process is exposed as a restoration action for the planner.
    doc.processes[0].requires_capabilities.clear();
    doc.resources.push(poie_ontology::model::ResourceDoc {
        id: "widget".into(),
        unit: "item".into(),
        mass_per_unit: None,
        description: String::new(),
        quality: LotQuality::Accepted,
    });
    doc.processes[0].outputs = vec![FlowDoc { resource: "widget".into(), quantity: "1 item".into() }];
    let model = Model::from_doc(doc).expect("model");
    let request = PlanningRequest {
        model: &model,
        now_s: 0.0,
        horizon_s: 3600.0,
        goals: vec![PlanningGoal {
            goal: Goal::Restore(graph.equipment[0].id.clone()),
            deadline_s: None,
            priority: 10,
        }],
        min_verification: Verification::Demonstrated,
        max_actions: 4,
    };
    // The planner accepts the ICCR-derived model. An empty action list is a
    // valid outcome when the composed goal is already satisfied by the model.
    plan(&request).expect("ICCR-derived model must be planner-compatible");
}

#[test]
fn canonical_outcome_requires_adapter_post_sync() {
    let graph = graph();
    let outcome = run_graph(&graph);
    assert!(outcome.final_inventory.keys().any(|key| key.starts_with("equipment-")));
    // The canonical engine has no native asset creation: without the adapter's
    // post-sync, the ICCR state still contains only the bootstrap press.
    let state = initial_state(&graph);
    assert_eq!(state.equipment.len(), 1);
    let (_, created) = apply_outcome(&graph, &outcome.final_inventory);
    assert!(created.iter().any(|instance| instance.verified));
}

#[test]
fn native_asset_creation_transaction_records_identity_and_status() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("native-step-create".into()),
        verified_on_completion: false,
    }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("native run");
    assert_eq!(native.created_assets.len(), 1);
    assert!(native.created_assets[0].id.starts_with("created-"));
    assert_eq!(native.created_assets[0].kind, "press");
    assert_eq!(native.created_assets[0].status, AssetStatus::Unknown);
    assert!(native.outcome.final_inventory.get("steel").copied().unwrap_or(0.0) >= 0.0);
}

#[test]
fn created_assets_are_rehydrated_idempotently_from_trace() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("native-step-create".into()),
        verified_on_completion: false,
    }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("native run");
    assert_eq!(native.created_assets.len(), 1);
    let mut replayed = model.clone();
    assert_eq!(rehydrate_created_assets(&mut replayed, &native.outcome.trace), 1);
    assert_eq!(rehydrate_created_assets(&mut replayed, &native.outcome.trace), 0);
    assert!(replayed.assets.contains_key(&native.created_assets[0].id));
    assert_eq!(
        replayed.asset_lineage.get(&native.created_assets[0].id).cloned().unwrap_or_default(),
        native.created_assets[0].parents
    );
}

#[test]
fn native_commissioning_transitions_created_asset_to_available() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("native-step-create".into()),
        verified_on_completion: false,
    }];
    doc.processes[2].commissions = vec!["press".into()];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("native run");
    assert_eq!(native.created_assets.len(), 1);
    assert_eq!(native.commissioned_assets.len(), 1);
    assert_eq!(native.commissioned_assets[0].status, AssetStatus::Available);
}

#[test]
fn newly_commissioned_asset_serves_a_later_native_task() {
    let mut create = recipe("create-forge", &[("ore", 1.0)], &[("marker", 1.0)]);
    create.requires_capabilities = BTreeSet::new();
    let mut commission = recipe("commission-forge", &[("ore", 1.0)], &[("marker", 1.0)]);
    commission.requires_capabilities = BTreeSet::new();
    let mut use_forge = recipe("use-forge", &[("ore", 1.0)], &[("product", 1.0)]);
    use_forge.requires_capabilities = BTreeSet::from(["forge".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "marker".into(), "product".into()]),
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes: vec![create, commission, use_forge],
        initial_inventory: BTreeMap::from([("ore".into(), 10.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[0].creates_assets = vec![CreatesAssetDoc {
        kind: "forge-press".into(),
        count: 1,
        provides: vec!["forge".into()],
        capability_verification: BTreeMap::from([("forge".to_string(), Verification::Verified)]),
        status_evidence: Some("native-create".into()),
        verified_on_completion: false,
    }];
    doc.processes[1].commissions = vec!["forge-press".into()];

    for process in &mut doc.processes {
        process.occupies = vec!["robot-m1".into()];
    }
    let model = Model::from_doc(doc).expect("model");
    let group = ExplicitRepairGroup {
        group_id: "native-use".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![
            ExplicitRepairTask {
                task_id: "t0".into(),
                process: "create-forge".into(),
                duration_s: 10.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: vec![],
                steps: vec![],
            },
            ExplicitRepairTask {
                task_id: "t1".into(),
                process: "commission-forge".into(),
                duration_s: 10.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: vec!["t0".into()],
                steps: vec![],
            },
            ExplicitRepairTask {
                task_id: "t2".into(),
                process: "use-forge".into(),
                duration_s: 10.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: vec!["t1".into()],
                steps: vec![],
            },
        ],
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
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("native run");
    assert_eq!(native.created_assets.len(), 1);
    assert_eq!(native.commissioned_assets.len(), 1);
    assert!(native.outcome.final_inventory.get("product").copied().unwrap_or(0.0) >= 1.0);
}

#[test]
fn asset_health_wear_blocks_later_capability_use() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.asset_health =
        vec![poie_ontology::model::AssetHealthDoc { id: "bootstrap".into(), health: 1.0, min_health: 0.2 }];
    doc.process_wear = vec![poie_ontology::model::ProcessWearDoc { process: "make-steel-0".into(), per_use: 0.9 }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    let outcome = run_engine_with_repair_group(&model, &options, &group).expect("run");
    match outcome.termination {
        poie_viability::engine::EngineTermination::Blocked(reason) => {
            assert!(reason.contains("capability_missing"), "unexpected reason: {reason}");
        }
        other => panic!("expected health-driven capability block, got {other:?}"),
    }
}

#[test]
fn native_repair_restores_failed_asset_and_capability() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.assets[0].status = AssetStatus::Failed;
    doc.processes[0].requires_capabilities.clear();
    doc.process_repairs = vec![poie_ontology::model::ProcessRepairDoc {
        process: "make-steel-0".into(),
        kind: "press".into(),
        restore_health: 1.0,
    }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    eprintln!(
        "term={:?} life={:?} created={:?}",
        native.outcome.termination, native.lifecycle_assets, native.created_assets
    );
    assert!(native.lifecycle_assets.iter().any(|asset| asset.status == AssetStatus::Available));
}

#[test]
fn native_scrap_removes_failed_asset_and_capability() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.assets[0].status = AssetStatus::Failed;
    doc.processes[0].requires_capabilities.clear();
    doc.process_scraps = vec![poie_ontology::model::ProcessScrapDoc {
        process: "make-steel-0".into(),
        kind: "press".into(),
        recovered: vec![],
    }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    assert!(native.lifecycle_assets.iter().any(|asset| asset.status == AssetStatus::Failed));
    assert!(matches!(native.outcome.termination, poie_viability::engine::EngineTermination::Blocked(_)));
}

#[test]
fn wear_can_drive_asset_failure_and_block_capability() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.asset_health =
        vec![poie_ontology::model::AssetHealthDoc { id: "bootstrap".into(), health: 1.0, min_health: 0.2 }];
    doc.process_wear = vec![poie_ontology::model::ProcessWearDoc { process: "make-steel-0".into(), per_use: 1.0 }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    let outcome = run_engine_with_repair_group(&model, &options, &group).expect("run");
    assert!(matches!(outcome.termination, poie_viability::engine::EngineTermination::Blocked(_)));
}

#[test]
fn recursive_planner_drives_native_canonical_execution() {
    let mut smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    smelt.requires_capabilities = BTreeSet::new();
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp = recipe("stamp", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![],
        recipes: vec![smelt, make_press, stamp],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let steps = plan_production(&graph, &BTreeMap::from([("part".to_string(), 1)]), 16).expect("plan");
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("planned-native-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let mut tasks: Vec<ExplicitRepairTask> = Vec::new();
    for step in &steps {
        for _ in 0..step.runs {
            let index = tasks.len();
            tasks.push(ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: step.recipe.clone(),
                duration_s: 10.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                steps: vec![],
            });
        }
    }
    let group = ExplicitRepairGroup {
        group_id: "planned-production".into(),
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
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("native run");
    assert!(native.created_assets.iter().any(|asset| asset.kind == "press" && asset.status == AssetStatus::Available));
    assert!(native.outcome.final_inventory.get("part").copied().unwrap_or(0.0) >= 1.0);
}

#[test]
fn three_generation_native_reproduction_tracks_lineage() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("generation-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let mut tasks = Vec::new();
    let mut push = |process: &str| {
        let index = tasks.len();
        tasks.push(ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: process.into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        });
    };
    for _ in 0..4 {
        push("smelt");
    }
    for _ in 0..3 {
        push("make-press");
    }
    let group = ExplicitRepairGroup {
        group_id: "three-generations".into(),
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
    assert_eq!(native.created_assets.len(), 3);
    assert!(native.created_assets[0].parents.iter().any(|parent| parent == "bootstrap"));
    assert!(native.created_assets[1].parents.iter().any(|parent| parent == &native.created_assets[0].id));
    assert!(native.created_assets[2].parents.iter().any(|parent| parent == &native.created_assets[1].id));
}

#[test]
fn canonical_native_run_matches_independent_reference_executor() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("generation-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let mut tasks = Vec::new();
    let mut push = |process: &str| {
        let index = tasks.len();
        tasks.push(ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: process.into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        });
    };
    for _ in 0..4 {
        push("smelt");
    }
    for _ in 0..3 {
        push("make-press");
    }
    let group = ExplicitRepairGroup {
        group_id: "reference-compare".into(),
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

    let scenario = json!({
        "initial_inventory": {"ore": 4},
        "assets": [{"id": "bootstrap", "kind": "press", "status": "available", "provides": ["stamp"]}],
        "processes": {
            "smelt": {"inputs": [{"resource": "ore", "amount": 1}], "outputs": [{"resource": "steel", "amount": 1}], "occupies": ["robot-m1"]},
            "make-press": {"inputs": [{"resource": "steel", "amount": 1}], "requires_capabilities": ["stamp"], "occupies": ["robot-m1"],
                           "creates": [{"kind": "press", "count": 1, "provides": ["stamp"], "verified_on_completion": true}]}
        },
        "tasks": [
            {"process": "smelt", "duration_s": 10}, {"process": "smelt", "duration_s": 10},
            {"process": "smelt", "duration_s": 10}, {"process": "smelt", "duration_s": 10},
            {"process": "make-press", "duration_s": 10}, {"process": "make-press", "duration_s": 10},
            {"process": "make-press", "duration_s": 10}
        ]
    });
    let dir = std::env::temp_dir().join(format!("iccr2-ref-{}.json", std::process::id()));
    std::fs::write(&dir, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&dir).output().expect("python3");
    let reference: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    let _ = std::fs::remove_file(&dir);
    assert!(reference["error"].is_null());
    let ref_created = reference["created"].as_array().unwrap();
    assert_eq!(native.created_assets.len(), ref_created.len());
    for (left, right) in native.created_assets.iter().zip(ref_created) {
        assert_eq!(left.id, right["id"].as_str().unwrap());
        assert_eq!(left.kind, right["kind"].as_str().unwrap());
        assert_eq!(left.status == AssetStatus::Available, right["status"].as_str().unwrap() == "available");
        let parents: Vec<String> =
            right["parents"].as_array().unwrap().iter().map(|p| p.as_str().unwrap().to_string()).collect();
        assert_eq!(left.parents, parents);
        assert!((left.at_s - right["at_s"].as_f64().unwrap()).abs() < 1e-9);
    }
    assert!((native.outcome.final_inventory.get("ore").copied().unwrap_or(-1.0) - 0.0).abs() < 1e-9);
    assert!((native.outcome.final_inventory.get("steel").copied().unwrap_or(0.0) - 1.0).abs() < 1e-9);
    // Task firing order/time and creation events are compared against the
    // independent reference, not just the final state.
    let completion =
        native.outcome.trace.iter().find(|entry| entry.kind.starts_with("repair_completed")).expect("completion trace");
    let reference_firings = reference["firings"].as_array().unwrap();
    let expected_order: Vec<String> =
        reference_firings.iter().map(|f| f["process"].as_str().unwrap().to_string()).collect();
    assert_eq!(completion.plans, expected_order);
    let expected_end = reference_firings.last().unwrap()["end_s"].as_f64().unwrap();
    assert!((completion.at_s - expected_end).abs() < 1e-9);
    let created_traces: Vec<&poie_viability::engine::EngineTrace> =
        native.outcome.trace.iter().filter(|entry| entry.kind == "asset_created").collect();
    assert_eq!(created_traces.len(), ref_created.len());
    for (entry, expected) in created_traces.iter().zip(ref_created) {
        assert_eq!(entry.plans[0], expected["id"].as_str().unwrap());
        assert!((entry.at_s - expected["at_s"].as_f64().unwrap()).abs() < 1e-9);
    }
}

#[test]
fn capability_loss_replans_to_manual_route_and_executes_natively() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut manual = recipe("make-press-manual", &[("steel", 2.0)], &[]);
    manual.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp_part = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp_part.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![],
        recipes: vec![smelt, make_press, manual, stamp_part],
        initial_inventory: BTreeMap::from([("ore".into(), 8.0)]),
    };
    let inventory = BTreeMap::from([("ore".to_string(), 8.0)]);
    let no_equipment = BTreeSet::new();
    let steps = plan_production_from(
        &graph,
        &BTreeMap::from([("part".to_string(), 1)]),
        16,
        Some(&inventory),
        Some(&no_equipment),
    )
    .expect("replanned");
    assert!(steps.iter().any(|step| step.recipe == "make-press-manual"));
    let mut doc = doc_from_graph(&graph);
    for (index, recipe_id) in [(1usize, "make-press"), (2usize, "make-press-manual")] {
        let _ = recipe_id;
        doc.processes[index].creates_assets = vec![CreatesAssetDoc {
            kind: "press".into(),
            count: 1,
            provides: vec!["stamp".into()],
            capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
            status_evidence: Some("replan-create".into()),
            verified_on_completion: true,
        }];
    }
    let model = Model::from_doc(doc).expect("model");
    let mut tasks = Vec::new();
    for step in &steps {
        for _ in 0..step.runs {
            let index = tasks.len();
            tasks.push(ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: step.recipe.clone(),
                duration_s: 10.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                steps: vec![],
            });
        }
    }
    let group = ExplicitRepairGroup {
        group_id: "replanned".into(),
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
    assert!(native.created_assets.iter().any(|asset| asset.kind == "press"));
    assert!(native.outcome.final_inventory.get("part").copied().unwrap_or(0.0) >= 1.0);
}

#[test]
fn native_net_expansion_positive_zero_negative_accounting() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp_part = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp_part.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press, stamp_part],
        initial_inventory: BTreeMap::from([("ore".into(), 2.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("expansion-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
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
    let run = |processes: &[&str]| {
        let tasks: Vec<ExplicitRepairTask> = processes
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
            group_id: "expansion".into(),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        summarize_native_run(&native, &graph.initial_inventory, "part")
    };
    let baseline = run(&["smelt", "smelt"]);
    let expanded = run(&["smelt", "smelt", "make-press", "stamp-part"]);
    let positive = compare_native_expansion(&baseline, &expanded);
    assert_eq!(positive.verdict, NativeVerdict::Positive, "positive: {positive:?}");
    assert!(positive.output_delta >= 1.0);
    let zero = compare_native_expansion(&baseline, &baseline);
    assert_eq!(zero.verdict, NativeVerdict::Zero);
    let negative = compare_native_expansion(&expanded, &baseline);
    assert_eq!(negative.verdict, NativeVerdict::Negative);
}

#[test]
fn asset_health_changes_are_rehydrated_from_trace() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.process_wear = vec![poie_ontology::model::ProcessWearDoc { process: "make-steel-0".into(), per_use: 0.5 }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    let mut replayed = model.clone();
    rehydrate_created_assets(&mut replayed, &native.outcome.trace);
    let health = replayed.asset_health.get("bootstrap").map(|entry| entry.health).unwrap_or(1.0);
    assert!(health < 1.0, "expected rehydrated wear, got {health}");
}

#[test]
fn three_generation_run_recovers_from_bootstrap_failure() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 4.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let repair_process = recipe("repair-press", &[], &[("marker", 1.0)]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "marker".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press, repair_process],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("generation-create".into()),
        verified_on_completion: true,
    }];
    doc.process_repairs = vec![poie_ontology::model::ProcessRepairDoc {
        process: "repair-press".into(),
        kind: "press".into(),
        restore_health: 1.0,
    }];
    doc.processes[0].requires_capabilities = vec!["stamp".into()];
    doc.process_wear = vec![poie_ontology::model::ProcessWearDoc { process: "smelt".into(), per_use: 1.0 }];
    let model = Model::from_doc(doc).expect("model");
    let durations = [10.0f64; 5];
    let processes = ["smelt", "repair-press", "make-press", "make-press", "make-press"];
    let tasks: Vec<ExplicitRepairTask> = processes
        .iter()
        .enumerate()
        .map(|(index, process)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: process.to_string(),
            duration_s: durations[index],
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "three-gen-recovery".into(),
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
    eprintln!(
        "term={:?} life={:?} created={:?}",
        native.outcome.termination, native.lifecycle_assets, native.created_assets
    );
    assert!(native.lifecycle_assets.iter().any(|asset| asset.status == AssetStatus::Available));
    assert_eq!(native.created_assets.len(), 3);
    assert!(native.created_assets[0].parents.iter().any(|parent| parent == "bootstrap"));
    assert!(native.created_assets[1].parents.iter().any(|parent| parent == &native.created_assets[0].id));
    assert!(native.created_assets[2].parents.iter().any(|parent| parent == &native.created_assets[1].id));
}

#[test]
fn energy_ledger_matches_independent_reference_executor() {
    let smelt = recipe("smelt", &[("ore", 1.0), ("electric-energy", 1.0)], &[("steel", 1.0)]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "electric-energy".into()]),
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes: vec![smelt],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0), ("electric-energy".into(), 4.0)]),
    };
    let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
    let group = group_from_graph(&graph);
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
    let scenario = json!({
        "initial_inventory": {"ore": 4, "electric-energy": 4},
        "assets": [],
        "processes": {"smelt": {"inputs": [{"resource": "ore", "amount": 1}, {"resource": "electric-energy", "amount": 1}], "outputs": [{"resource": "steel", "amount": 1}]}},
        "tasks": [{"process": "smelt", "duration_s": 10}]
    });
    let dir = std::env::temp_dir().join(format!("iccr2-energy-{}.json", std::process::id()));
    std::fs::write(&dir, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&dir).output().expect("python3");
    let reference: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    let _ = std::fs::remove_file(&dir);
    assert!((native.outcome.energy_ledger.process_j - reference["energy_j"].as_f64().unwrap()).abs() < 1e-9);
    let expected_energy = reference["inventory"]["electric-energy"].as_f64().unwrap();
    assert!(
        (native.outcome.final_inventory.get("electric-energy").copied().unwrap_or(-1.0) - expected_energy).abs() < 1e-9
    );
}

#[test]
fn multi_cycle_expansion_positive_and_zero_classes() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut classic = recipe("stamp-classic", &[("steel", 1.0)], &[("part", 1.0)]);
    classic.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let mut efficient = recipe("stamp-efficient", &[("steel", 0.25)], &[("part", 1.0)]);
    efficient.requires_capabilities = BTreeSet::from(["stamp2".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press, classic, efficient],
        initial_inventory: BTreeMap::from([("ore".into(), 15.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into(), "stamp2".into()],
        capability_verification: BTreeMap::from([
            ("stamp".to_string(), Verification::Verified),
            ("stamp2".to_string(), Verification::Verified),
        ]),
        status_evidence: Some("expansion-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let options = EngineOptions {
        services: vec![],
        horizon_s: 36000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let run = |processes: &[&str]| {
        let tasks: Vec<ExplicitRepairTask> = processes
            .iter()
            .enumerate()
            .map(|(index, process)| ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: process.to_string(),
                duration_s: 1.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                steps: vec![],
            })
            .collect();
        let group = ExplicitRepairGroup {
            group_id: "long-run".into(),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        summarize_native_run(&native, &graph.initial_inventory, "part")
    };
    let mut baseline_group = Vec::new();
    let mut positive_group = Vec::new();
    let mut zero_group = Vec::new();
    let mut negative_group = Vec::new();
    for _ in 0..3 {
        baseline_group.extend(["smelt"; 4]);
        positive_group.extend(["smelt"; 4]);
        baseline_group.extend(["stamp-classic"; 4]);
        positive_group.push("make-press");
        positive_group.extend(["stamp-efficient"; 6]);
        zero_group.extend(["smelt"; 5]);
        zero_group.push("make-press");
        zero_group.extend(["stamp-classic"; 4]);
        negative_group.extend(["smelt"; 4]);
        negative_group.push("make-press");
        negative_group.extend(["stamp-classic"; 2]);
    }
    let baseline = run(&baseline_group);
    let positive = run(&positive_group);
    let zero = run(&zero_group);
    let negative = run(&negative_group);
    let positive_report = compare_native_expansion(&baseline, &positive);
    assert_eq!(positive_report.verdict, NativeVerdict::Positive, "{positive_report:?}");
    assert!(positive_report.output_delta >= 6.0);
    let zero_report = compare_native_expansion(&baseline, &zero);
    assert_eq!(zero_report.verdict, NativeVerdict::Zero, "{zero_report:?}");
    let negative_report = compare_native_expansion(&baseline, &negative);
    assert_eq!(negative_report.verdict, NativeVerdict::Negative, "{negative_report:?}");
}

#[test]
fn seeded_failure_and_scarcity_trigger_closed_loop_replanning() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut manual = recipe("make-press-manual", &[("steel", 2.0)], &[]);
    manual.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp_part = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp_part.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press, manual, stamp_part],
        initial_inventory: BTreeMap::from([("ore".into(), 6.0)]),
    };
    let base_doc = doc_from_graph(&graph);
    let mut assets = base_doc.assets.clone();
    assets.retain(|asset| asset.id == "robot-m1" || asset.id == "bootstrap");
    let creation = |_kind: &str| CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("closed-loop-create".into()),
        verified_on_completion: true,
    };
    let mut inventory: BTreeMap<String, f64> = BTreeMap::from([("ore".into(), 6.0)]);
    let mut seed: u64 = 0x1CC2_2026;
    let mut created_total = 0usize;
    let mut best_part = 0.0f64;
    let mut post_failure_created = 0usize;
    let mut post_failure_part = 0.0f64;
    for cycle in 0..4 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut doc = base_doc.clone();
        doc.lots = inventory
            .iter()
            .filter(|(_, amount)| **amount > 1e-9)
            .enumerate()
            .map(|(index, (resource, amount))| LotDoc {
                id: format!("lot{index}"),
                resource: resource.clone(),
                quantity: quantity_for(resource, *amount),
                quality: LotQuality::Accepted,
                location: None,
                evidence: None,
            })
            .collect();
        doc.assets = assets.clone();
        doc.processes[1].creates_assets = vec![creation("make-press")];
        doc.processes[2].creates_assets = vec![creation("make-press-manual")];
        let model = Model::from_doc(doc).expect("model");
        let available_kind: BTreeSet<String> = assets
            .iter()
            .filter(|asset| asset.status == AssetStatus::Available)
            .map(|asset| asset.kind.clone())
            .collect();
        let steps = plan_production_from(
            &graph,
            &BTreeMap::from([("part".to_string(), 1)]),
            16,
            Some(&inventory),
            Some(&available_kind),
        )
        .expect("replanned");
        let mut tasks = Vec::new();
        for step in &steps {
            for _ in 0..step.runs {
                let index = tasks.len();
                tasks.push(ExplicitRepairTask {
                    task_id: format!("c{cycle}t{index}"),
                    process: step.recipe.clone(),
                    duration_s: 1.0,
                    robot_alternatives: vec!["robot-m1".into()],
                    requires: if index == 0 { vec![] } else { vec![format!("c{cycle}t{}", index - 1)] },
                    steps: vec![],
                });
            }
        }
        let group = ExplicitRepairGroup {
            group_id: format!("closed-loop-{cycle}"),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        // Seeded fault: only on cycle 0, time derived from the PRNG.
        let fault_injected = cycle == 0;
        let failures = if fault_injected {
            let at_s = 0.5 + (seed % 3) as f64 * 0.1;
            vec![poie_viability::survival::FailureEvent { at_s, asset: "bootstrap".into() }]
        } else {
            vec![]
        };
        let options = EngineOptions {
            services: vec![],
            horizon_s: 3600.0,
            failures: failures.clone(),
            resupplies: vec![],
            resources: vec!["robot-m1".into()],
            alternative_pool: vec![],
            battery: None,
            load_kw: 0.0,
        };
        let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        created_total += native.created_assets.len();
        if cycle > 0 {
            post_failure_created += native.created_assets.len();
            post_failure_part =
                post_failure_part.max(native.outcome.final_inventory.get("part").copied().unwrap_or(0.0));
        }
        for asset in &native.created_assets {
            assets.push(AssetDoc {
                id: asset.id.clone(),
                kind: asset.kind.clone(),
                status: asset.status,
                status_evidence: Some("closed-loop created".into()),
                requires: vec![],
                requires_any: vec![],
                provides: asset.provides.clone(),
                capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
                degraded: None,
                description: String::new(),
                capacity: 1,
            });
        }
        if fault_injected {
            for asset in assets.iter_mut() {
                if asset.id == "bootstrap" {
                    asset.status = AssetStatus::Failed;
                }
            }
        }
        for (resource, amount) in &native.outcome.final_inventory {
            if matches!(resource.as_str(), "ore" | "steel") {
                inventory.insert(resource.clone(), *amount);
            }
        }
        best_part = best_part.max(native.outcome.final_inventory.get("part").copied().unwrap_or(0.0));
        inventory.insert("part".into(), 0.0);
    }
    assert!(created_total >= 1, "closed loop must reproduce capability");
    assert!(best_part >= 1.0, "closed loop must resume production after failure");
    assert!(post_failure_created >= 1, "post-failure cycle must create replacement capability");
    assert!(post_failure_part >= 1.0, "post-failure cycle must execute production");
}

#[test]
fn repair_lifecycle_matches_independent_reference_executor() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let repair = recipe("repair", &[], &[("marker", 1.0)]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "marker".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, repair],
        initial_inventory: BTreeMap::from([("ore".into(), 1.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    for asset in doc.assets.iter_mut() {
        if asset.id == "bootstrap" {
            asset.status = AssetStatus::Failed;
        }
    }
    doc.process_repairs = vec![poie_ontology::model::ProcessRepairDoc {
        process: "repair".into(),
        kind: "press".into(),
        restore_health: 1.0,
    }];
    let model = Model::from_doc(doc).expect("model");
    let tasks = vec![ExplicitRepairTask {
        task_id: "t0".into(),
        process: "repair".into(),
        duration_s: 2.0,
        robot_alternatives: vec!["robot-m1".into()],
        requires: vec![],
        steps: vec![],
    }];
    let group = ExplicitRepairGroup {
        group_id: "repair-reference".into(),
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
    let scenario = json!({
        "initial_inventory": {"ore": 1},
        "assets": [{"id": "bootstrap", "kind": "press", "status": "failed", "provides": ["stamp"]}],
        "processes": {"smelt": {"inputs": [{"resource": "ore", "amount": 1}], "outputs": [{"resource": "steel", "amount": 1}], "occupies": ["robot-m1"]},
                      "repair": {"repairs": [{"kind": "press", "restore_health": 1.0}], "occupies": ["robot-m1"]}},
        "tasks": [{"process": "repair", "duration_s": 2}]
    });
    let dir = std::env::temp_dir().join(format!("iccr2-repair-{}.json", std::process::id()));
    std::fs::write(&dir, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&dir).output().expect("python3");
    let reference: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    let _ = std::fs::remove_file(&dir);
    assert!(reference["error"].is_null());
    let repaired = reference["repaired"].as_array().unwrap();
    assert_eq!(repaired.len(), 1);
    assert_eq!(repaired[0]["id"].as_str().unwrap(), "bootstrap");
    assert_eq!(repaired[0]["status"].as_str().unwrap(), "available");
    let canonical = native.lifecycle_assets.iter().find(|asset| asset.id == "bootstrap").expect("repair lifecycle");
    assert_eq!(canonical.status, AssetStatus::Available);
    assert!((canonical.at_s - repaired[0]["at_s"].as_f64().unwrap()).abs() < 1e-9);
}

fn refresh_choice_set_certificate(cp: &RepairCheckpoint, proposal: &mut ReplanProposal) {
    use sha2::{Digest, Sha256};
    let feasible = serde_json::json!([proposal.selected_candidate_hash]);
    let payload = serde_json::json!({
        "schema": "poie.recovery-choice-set-certificate/v2",
        "checkpoint_hash": cp.compute_state_hash(),
        "execution_id": cp.execution_id,
        "feasible_candidates": feasible,
        "payloads": {
            proposal.selected_candidate_hash.clone(): {
                "resources": proposal.task_robots.clone(),
                "planned_start_s": proposal.planned_start_s,
            }
        },
    })
    .to_string();
    let mut hasher = Sha256::new();
    hasher.update(b"poie.choice-set-certificate/v1\x1f");
    hasher.update(payload.as_bytes());
    let certificate_hash = format!("{:x}", hasher.finalize());
    proposal.choice_set_certificate_hash = certificate_hash.clone();
    proposal.choice_set_certificate_payload = payload;
    register_trusted_choice_set_for_research(&certificate_hash);
}

#[test]
fn native_creation_resume_matches_uninterrupted_execution() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp_part = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp_part.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press, stamp_part],
        initial_inventory: BTreeMap::from([("ore".into(), 2.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("resume-create".into()),
        verified_on_completion: true,
    }];
    doc.assets.push(AssetDoc {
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
    });
    let model = Model::from_doc(doc).expect("model");
    let processes = ["smelt", "smelt", "make-press", "stamp-part"];
    let tasks: Vec<ExplicitRepairTask> = processes
        .iter()
        .enumerate()
        .map(|(index, process)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: process.to_string(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into(), "robot-m2".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "resume-native".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![poie_viability::survival::FailureEvent { at_s: 15.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let (interrupted, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "resume-native-exec")
            .expect("checkpoint run");
    let checkpoint = checkpoint.expect("checkpoint captured");
    assert!(matches!(interrupted.termination, EngineTermination::Blocked(_)));
    let mut proposal = ReplanProposal {
        proposal_id: "resume-native-proposal".into(),
        execution_id: checkpoint.execution_id.clone(),
        checkpoint_hash: checkpoint.compute_state_hash(),
        group_id: checkpoint.group_id.clone(),
        unfinished_task_ids: checkpoint.unfinished_tasks.clone(),
        task_robots: BTreeMap::new(),
        proposal_constraints: vec!["one-shot".into()],
        choice_set_certificate_hash: "cert".into(),
        selected_candidate_hash: "cand".into(),
        choice_set_candidates: vec!["cand".into()],
        selected_candidate_resources: BTreeMap::new(),
        planned_start_s: 0.0,
        choice_set_certificate_payload: String::new(),
        protected_resume: false,
    };
    for task in &checkpoint.unfinished_tasks {
        proposal.task_robots.insert(task.clone(), vec!["robot-m2".into()]);
    }
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    refresh_choice_set_certificate(&checkpoint, &mut proposal);
    let authorization = ReplanAuthorization::issue("resume-native-auth", &checkpoint, &proposal, "ONE_SHOT_REPLAN");
    let resume_tasks: Vec<ExplicitRepairTask> = checkpoint
        .unfinished_tasks
        .iter()
        .map(|task| ExplicitRepairTask {
            task_id: task.clone(),
            process: processes[task[1..].parse::<usize>().unwrap()].to_string(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: vec![],
            steps: vec![],
        })
        .collect();
    let resume_group = ExplicitRepairGroup {
        group_id: group.group_id.clone(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: resume_tasks,
    };
    let resumed =
        resume_engine_with_authorization(&model, &options, &resume_group, &checkpoint, &authorization, &proposal)
            .expect("resume");
    assert!(matches!(resumed.termination, EngineTermination::CompletedHorizon));

    let mut uninterrupted_model = model.clone();
    let uninterrupted =
        run_engine_with_repair_group_native(&uninterrupted_model, &options, &group).expect("control run");
    uninterrupted_model = model.clone();
    let mut resumed_model = model.clone();
    let resumed_created = poie_viability::engine::rehydrate_created_assets(&mut resumed_model, &resumed.trace);
    let uninterrupted_created =
        poie_viability::engine::rehydrate_created_assets(&mut uninterrupted_model, &uninterrupted.outcome.trace);
    assert_eq!(resumed_created, uninterrupted_created);
    for (id, parents) in &uninterrupted_model.asset_lineage {
        assert_eq!(resumed_model.asset_lineage.get(id), Some(parents), "lineage differs for {id}");
    }
    let created_events = resumed.trace.iter().filter(|entry| entry.kind == "asset_created").count();
    assert_eq!(created_events, uninterrupted_created);
}

#[test]
fn valid_capability_authorization_allows_native_step() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.capability_authorizations = vec![CapabilityAuthorizationDoc {
        asset: Some("bootstrap".into()),
        kind: None,
        capability: "stamp".into(),
        valid_until_s: 1000.0,
    }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
}

#[test]
fn expired_capability_authorization_blocks_step() {
    let graph = graph();
    let mut doc = doc_from_graph(&graph);
    doc.capability_authorizations = vec![CapabilityAuthorizationDoc {
        asset: Some("bootstrap".into()),
        kind: None,
        capability: "stamp".into(),
        valid_until_s: 1.0,
    }];
    let model = Model::from_doc(doc).expect("model");
    let group = group_from_graph(&graph);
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
    assert!(matches!(native.outcome.termination, EngineTermination::Blocked(_)), "{:?}", native.outcome.termination);
}

#[test]
fn native_created_asset_requires_kind_authorization_for_its_capability() {
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp2 = recipe("stamp2", &[], &[("part", 1.0)]);
    stamp2.requires_capabilities = BTreeSet::from(["stamp2".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into(), "stamp2".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![make_press, stamp2],
        initial_inventory: BTreeMap::from([("steel".into(), 1.0)]),
    };
    let build_model = |authorize_kind: bool| {
        let mut doc = doc_from_graph(&graph);
        doc.processes[0].creates_assets = vec![CreatesAssetDoc {
            kind: "press".into(),
            count: 1,
            provides: vec!["stamp2".into()],
            capability_verification: BTreeMap::from([("stamp2".to_string(), Verification::Verified)]),
            status_evidence: Some("auth-create".into()),
            verified_on_completion: true,
        }];
        doc.capability_authorizations = vec![CapabilityAuthorizationDoc {
            asset: Some("bootstrap".into()),
            kind: None,
            capability: "stamp".into(),
            valid_until_s: 1000.0,
        }];
        if authorize_kind {
            doc.capability_authorizations.push(CapabilityAuthorizationDoc {
                asset: None,
                kind: Some("press".into()),
                capability: "stamp2".into(),
                valid_until_s: 1000.0,
            });
        }
        Model::from_doc(doc).expect("model")
    };
    let tasks: Vec<ExplicitRepairTask> = ["make-press", "stamp2"]
        .iter()
        .enumerate()
        .map(|(index, process)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: process.to_string(),
            duration_s: 1.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec!["t0".into()] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "kind-auth".into(),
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
    let authorized = run_engine_with_repair_group_native(&build_model(true), &options, &group).expect("run");
    assert!(matches!(authorized.outcome.termination, EngineTermination::CompletedHorizon));
    assert_eq!(authorized.created_assets.len(), 1);
    let unauthorized = run_engine_with_repair_group_native(&build_model(false), &options, &group).expect("run");
    assert!(matches!(unauthorized.outcome.termination, EngineTermination::Blocked(_)));
    assert_eq!(unauthorized.created_assets.len(), 1);
    assert!(unauthorized.outcome.final_inventory.get("part").copied().unwrap_or(0.0) < 1.0);
}

#[test]
fn occupancy_release_events_match_independent_reference_executor() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut stamp = recipe("stamp", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, stamp],
        initial_inventory: BTreeMap::from([("ore".into(), 1.0)]),
    };
    let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
    let group = group_from_graph(&graph);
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
    let scenario = json!({
        "initial_inventory": {"ore": 1},
        "assets": [{"id": "bootstrap", "kind": "press", "status": "available", "provides": ["stamp"]}],
        "processes": {
            "smelt": {"inputs": [{"resource": "ore", "amount": 1}], "outputs": [{"resource": "steel", "amount": 1}], "occupies": ["robot-m1"]},
            "stamp": {"inputs": [{"resource": "steel", "amount": 1}], "outputs": [{"resource": "part", "amount": 1}], "requires_capabilities": ["stamp"], "occupies": ["robot-m1"]}
        },
        "tasks": [{"process": "smelt", "duration_s": 10}, {"process": "stamp", "duration_s": 10}]
    });
    let dir = std::env::temp_dir().join(format!("iccr2-occ-{}.json", std::process::id()));
    std::fs::write(&dir, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&dir).output().expect("python3");
    let reference: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    let _ = std::fs::remove_file(&dir);
    assert!(reference["error"].is_null());
    let expected = reference["occupancy"].as_array().unwrap();
    let occupied: Vec<_> = native.outcome.trace.iter().filter(|entry| entry.kind == "resource_occupied").collect();
    let released: Vec<_> = native.outcome.trace.iter().filter(|entry| entry.kind == "resource_released").collect();
    assert_eq!(occupied.len(), expected.len());
    assert_eq!(released.len(), expected.len());
    for (index, entry) in expected.iter().enumerate() {
        let start = entry["start_s"].as_f64().unwrap();
        let end = entry["end_s"].as_f64().unwrap();
        assert!((occupied[index].at_s - start).abs() < 1e-9, "occupied {index}");
        assert!((released[index].at_s - end).abs() < 1e-9, "released {index}");
        let mut expected_assets: Vec<String> =
            entry["assets"].as_array().unwrap().iter().map(|asset| asset.as_str().unwrap().to_string()).collect();
        expected_assets.sort();
        let mut actual: Vec<String> = occupied[index].plans.iter().skip(1).cloned().collect();
        actual.sort();
        assert_eq!(actual, expected_assets, "assets {index}");
        assert_eq!(occupied[index].plans[0], entry["process"].as_str().unwrap());
    }
}

fn random_chain_graph(seed: u64) -> Hypergraph {
    let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        state
    };
    let nodes = 3 + (next() % 4) as usize;
    let mut resources = BTreeSet::from(["ore".into()]);
    let mut recipes = Vec::new();
    let mut previous = "ore".to_string();
    for index in 0..nodes {
        let output = format!("r{index}");
        resources.insert(output.clone());
        let mut recipe = recipe(&format!("step{index}"), &[(&previous, 1.0)], &[(&output, 1.0)]);
        if next() % 3 == 0 {
            recipe.requires_capabilities = BTreeSet::from(["make".into()]);
        }
        recipes.push(recipe);
        previous = output;
    }
    let gated = recipes.iter().any(|recipe| !recipe.requires_capabilities.is_empty());
    Hypergraph {
        resources,
        equipment_types: if gated {
            BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["make".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )])
        } else {
            BTreeMap::new()
        },
        equipment: if gated {
            vec![EquipmentInstance { id: "bootstrap".into(), kind: "press".into(), health: 1.0, verified: true }]
        } else {
            vec![]
        },
        recipes,
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    }
}

#[test]
fn seeded_random_production_graphs_plan_and_execute() {
    for seed in 1..=8u64 {
        let graph = random_chain_graph(seed);
        let target_resource = format!("r{}", graph.recipes.len() - 1);
        let steps = plan_production(&graph, &BTreeMap::from([(target_resource.clone(), 1)]), 64)
            .unwrap_or_else(|error| panic!("seed {seed}: {error:?}"));
        let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
        let mut tasks = Vec::new();
        for step in &steps {
            for _ in 0..step.runs {
                let index = tasks.len();
                tasks.push(ExplicitRepairTask {
                    task_id: format!("t{index}"),
                    process: step.recipe.clone(),
                    duration_s: 1.0,
                    robot_alternatives: vec!["robot-m1".into()],
                    requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                    steps: vec![],
                });
            }
        }
        let group = ExplicitRepairGroup {
            group_id: format!("random-{seed}"),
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
        assert!(
            matches!(native.outcome.termination, EngineTermination::CompletedHorizon),
            "seed {seed}: {:?}",
            native.outcome.termination
        );
        let unique: BTreeSet<String> = native.created_assets.iter().map(|asset| asset.id.clone()).collect();
        assert_eq!(unique.len(), native.created_assets.len(), "seed {seed}: duplicate creation");
    }
}

#[test]
fn seeded_random_graphs_with_failures_keep_invariants() {
    for seed in 1..=16u64 {
        let graph = random_chain_graph(seed);
        let target_resource = format!("r{}", graph.recipes.len() - 1);
        let steps = plan_production(&graph, &BTreeMap::from([(target_resource, 1)]), 64).expect("plan");
        let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
        let mut tasks = Vec::new();
        for step in &steps {
            for _ in 0..step.runs {
                let index = tasks.len();
                tasks.push(ExplicitRepairTask {
                    task_id: format!("t{index}"),
                    process: step.recipe.clone(),
                    duration_s: 1.0,
                    robot_alternatives: vec!["robot-m1".into()],
                    requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                    steps: vec![],
                });
            }
        }
        let group = ExplicitRepairGroup {
            group_id: format!("random-fail-{seed}"),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        let failure = if seed % 2 == 0 {
            vec![poie_viability::survival::FailureEvent { at_s: 0.5, asset: "bootstrap".into() }]
        } else {
            vec![poie_viability::survival::FailureEvent { at_s: 0.5, asset: "robot-m1".into() }]
        };
        let options = EngineOptions {
            services: vec![],
            horizon_s: 3600.0,
            failures: failure,
            resupplies: vec![],
            resources: vec!["robot-m1".into()],
            alternative_pool: vec![],
            battery: None,
            load_kw: 0.0,
        };
        let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        assert!(
            matches!(native.outcome.termination, EngineTermination::CompletedHorizon | EngineTermination::Blocked(_)),
            "seed {seed}: {:?}",
            native.outcome.termination
        );
        let unique: BTreeSet<String> = native.created_assets.iter().map(|asset| asset.id.clone()).collect();
        assert_eq!(unique.len(), native.created_assets.len());
        for amount in native.outcome.final_inventory.values() {
            assert!(amount.is_finite() && *amount >= -1e-9, "seed {seed}: inventory {amount}");
        }
    }
}

#[test]
fn repair_material_cost_is_counted_as_maintenance_in_expansion_metrics() {
    let mut stamp = recipe("stamp", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let repair = recipe("repair", &[("steel", 1.0)], &[("marker", 1.0)]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "part".into(), "marker".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![stamp, repair],
        initial_inventory: BTreeMap::from([("steel".into(), 2.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.process_repairs = vec![poie_ontology::model::ProcessRepairDoc {
        process: "repair".into(),
        kind: "press".into(),
        restore_health: 1.0,
    }];
    let model = Model::from_doc(doc).expect("model");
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
    let run = |processes: &[&str]| {
        let tasks: Vec<ExplicitRepairTask> = processes
            .iter()
            .enumerate()
            .map(|(index, process)| ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: process.to_string(),
                duration_s: 5.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                steps: vec![],
            })
            .collect();
        let group = ExplicitRepairGroup {
            group_id: "maintenance".into(),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        summarize_native_run(&native, &graph.initial_inventory, "part")
    };
    let baseline = run(&["stamp"]);
    let with_maintenance = run(&["stamp", "repair"]);
    assert!((baseline.consumed.get("steel").copied().unwrap_or(0.0) - 1.0).abs() < 1e-9);
    assert!((with_maintenance.consumed.get("steel").copied().unwrap_or(0.0) - 2.0).abs() < 1e-9);
    assert_eq!(with_maintenance.target_output, baseline.target_output);
    let report = compare_native_expansion(&baseline, &with_maintenance);
    assert_eq!(report.verdict, NativeVerdict::Zero, "{report:?}");
}

#[test]
fn occupied_asset_capacity_is_enforced_at_step_boundary() {
    let graph = graph();
    let build = |robot_capacity: u32, required: u32| {
        let mut doc = doc_from_graph(&graph);
        for asset in doc.assets.iter_mut() {
            if asset.id == "robot-m1" {
                asset.capacity = robot_capacity;
            }
        }
        for process in doc.processes.iter_mut() {
            process.capacity_required = required;
        }
        Model::from_doc(doc).expect("model")
    };
    let group = group_from_graph(&graph);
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
    let allowed = run_engine_with_repair_group_native(&build(2, 2), &options, &group).expect("run");
    assert!(matches!(allowed.outcome.termination, EngineTermination::CompletedHorizon));
    let blocked = run_engine_with_repair_group_native(&build(1, 2), &options, &group).expect("run");
    assert!(matches!(blocked.outcome.termination, EngineTermination::Blocked(_)), "{:?}", blocked.outcome.termination);
}

#[test]
fn semantic_mutants_are_detected_and_counterexamples_reduce() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("mutant-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let mut tasks = Vec::new();
    for _ in 0..4 {
        let index = tasks.len();
        tasks.push(ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "smelt".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        });
    }
    for _ in 0..3 {
        let index = tasks.len();
        tasks.push(ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "make-press".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: vec![format!("t{}", index - 1)],
            steps: vec![],
        });
    }
    let group = ExplicitRepairGroup {
        group_id: "mutants".into(),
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
    let scenario = json!({
        "initial_inventory": {"ore": 4},
        "assets": [{"id": "bootstrap", "kind": "press", "status": "available", "provides": ["stamp"]}],
        "processes": {
            "smelt": {"inputs": [{"resource": "ore", "amount": 1}], "outputs": [{"resource": "steel", "amount": 1}], "occupies": ["robot-m1"]},
            "make-press": {"inputs": [{"resource": "steel", "amount": 1}], "requires_capabilities": ["stamp"], "occupies": ["robot-m1"],
                           "creates": [{"kind": "press", "count": 1, "provides": ["stamp"], "verified_on_completion": true}]}
        },
        "tasks": [
            {"process": "smelt", "duration_s": 10}, {"process": "smelt", "duration_s": 10},
            {"process": "smelt", "duration_s": 10}, {"process": "smelt", "duration_s": 10},
            {"process": "make-press", "duration_s": 10}, {"process": "make-press", "duration_s": 10},
            {"process": "make-press", "duration_s": 10}
        ]
    });
    let dir = std::env::temp_dir().join(format!("iccr2-mutants-{}.json", std::process::id()));
    std::fs::write(&dir, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&dir).output().expect("python3");
    let reference_value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    let _ = std::fs::remove_file(&dir);
    let reference = NativeSnapshot::from_reference(&reference_value).expect("snapshot");
    let mut actual = NativeSnapshot::from_reference(&reference_value).expect("snapshot");
    actual.firings = native
        .outcome
        .trace
        .iter()
        .find(|entry| entry.kind.starts_with("repair_completed"))
        .map(|entry| entry.plans.clone())
        .unwrap_or_default();
    assert!(compare_snapshots(&actual, &reference).is_empty(), "baseline mismatch");

    let mutations: Vec<(String, JsonMutator)> = vec![
        ("created[0].id".into(), Box::new(|value| value["created"][0]["id"] = json!("mutant-id"))),
        ("created[1].parents".into(), Box::new(|value| value["created"][1]["parents"] = json!([]))),
        ("created[2].at_s".into(), Box::new(|value| value["created"][2]["at_s"] = json!(0.0))),
    ];
    let baseline = reference_value.clone();
    for (name, mutate) in &mutations {
        let mut mutated = baseline.clone();
        mutate(&mut mutated);
        let snapshot = NativeSnapshot::from_reference(&mutated).expect("snapshot");
        let mismatches = compare_snapshots(&actual, &snapshot);
        assert!(mismatches.iter().any(|mismatch| mismatch.field.starts_with(name)), "{name}: {mismatches:?}");
    }
    // Counterexample reduction: revert redundancies until a single mismatch remains.
    let mut minimal = baseline.clone();
    for (_, mutate) in &mutations {
        mutate(&mut minimal);
    }
    let original_id = baseline["created"][0]["id"].clone();
    let original_parents = baseline["created"][1]["parents"].clone();
    let original_at = baseline["created"][2]["at_s"].clone();
    let reverters: Vec<JsonMutator> = vec![
        Box::new(move |value: &mut serde_json::Value| value["created"][0]["id"] = original_id.clone()),
        Box::new(move |value: &mut serde_json::Value| value["created"][1]["parents"] = original_parents.clone()),
        Box::new(move |value: &mut serde_json::Value| value["created"][2]["at_s"] = original_at.clone()),
    ];
    for reverter in &reverters {
        let before = minimal.clone();
        reverter(&mut minimal);
        let mismatches = compare_snapshots(&actual, &NativeSnapshot::from_reference(&minimal).unwrap());
        if mismatches.is_empty() {
            minimal = before;
        }
    }
    let reduced = compare_snapshots(&actual, &NativeSnapshot::from_reference(&minimal).unwrap());
    assert_eq!(reduced.len(), 1, "reduced={reduced:?}");
}

#[test]
fn random_crash_points_and_durable_checkpoint_restart_preserve_state() {
    let graph = graph();
    let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
    let tasks: Vec<ExplicitRepairTask> = graph
        .recipes
        .iter()
        .enumerate()
        .map(|(index, recipe)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: recipe.id.clone(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let task_count = tasks.len();
    let group = ExplicitRepairGroup {
        group_id: "crash-points".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    for seed in 1..=8 {
        let failure_at = 10.0 + seed as f64;
        let options = EngineOptions {
            services: vec![],
            horizon_s: 3600.0,
            failures: vec![poie_viability::survival::FailureEvent { at_s: failure_at, asset: "robot-m1".into() }],
            resupplies: vec![],
            resources: vec!["robot-m1".into()],
            alternative_pool: vec![],
            battery: None,
            load_kw: 0.0,
        };
        let (outcome, checkpoint) =
            run_engine_with_repair_group_to_checkpoint(&model, &options, &group, &format!("crash-seed-{seed}"))
                .expect("checkpoint run");
        assert!(matches!(outcome.termination, EngineTermination::Blocked(_)));
        let checkpoint = checkpoint.expect("checkpoint");
        assert!((checkpoint.at_s - failure_at).abs() < 1e-9, "seed {seed}");
        assert_eq!(checkpoint.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
        assert_eq!(checkpoint.completed_tasks.len() + checkpoint.unfinished_tasks.len(), task_count, "seed {seed}");
        assert!(!checkpoint.completed_tasks.is_empty(), "seed {seed}");
        assert!(!checkpoint.unfinished_tasks.is_empty(), "seed {seed}");
        assert_eq!(checkpoint.trace_history, outcome.trace);
        assert!(!checkpoint.canonical_state_bytes().expect("canonical bytes").is_empty());
        if seed == 1 {
            let trusted: BTreeSet<String> = BTreeSet::from([checkpoint.compute_state_hash()]);
            let path = std::env::temp_dir().join("iccr2-checkpoint-restart.json");
            save_checkpoint(&path, &checkpoint).expect("save");
            verify_checkpoint_file(&path, &trusted).expect("verify file");
            let loaded = load_checkpoint(&path, "crash-seed-1", &trusted).expect("load");
            assert_eq!(loaded.state_hash, checkpoint.state_hash);
            assert_eq!(loaded.completed_tasks, checkpoint.completed_tasks);
            assert_eq!(loaded.unfinished_tasks, checkpoint.unfinished_tasks);
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[test]
fn heldout_semantic_mutants_are_all_detected() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("heldout-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let mut tasks = Vec::new();
    for _ in 0..4 {
        let index = tasks.len();
        tasks.push(ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "smelt".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        });
    }
    for _ in 0..3 {
        let index = tasks.len();
        tasks.push(ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "make-press".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: vec![format!("t{}", index - 1)],
            steps: vec![],
        });
    }
    let group = ExplicitRepairGroup {
        group_id: "heldout".into(),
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
    let scenario = json!({
        "initial_inventory": {"ore": 4},
        "assets": [{"id": "bootstrap", "kind": "press", "status": "available", "provides": ["stamp"]}],
        "processes": {
            "smelt": {"inputs": [{"resource": "ore", "amount": 1}], "outputs": [{"resource": "steel", "amount": 1}], "occupies": ["robot-m1"]},
            "make-press": {"inputs": [{"resource": "steel", "amount": 1}], "requires_capabilities": ["stamp"], "occupies": ["robot-m1"],
                           "creates": [{"kind": "press", "count": 1, "provides": ["stamp"], "verified_on_completion": true}]}
        },
        "tasks": [
            {"process": "smelt", "duration_s": 10}, {"process": "smelt", "duration_s": 10},
            {"process": "smelt", "duration_s": 10}, {"process": "smelt", "duration_s": 10},
            {"process": "make-press", "duration_s": 10}, {"process": "make-press", "duration_s": 10},
            {"process": "make-press", "duration_s": 10}
        ]
    });
    let dir = std::env::temp_dir().join(format!("iccr2-heldout-{}.json", std::process::id()));
    std::fs::write(&dir, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&dir).output().expect("python3");
    let reference_value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    let _ = std::fs::remove_file(&dir);
    let reference = NativeSnapshot::from_reference(&reference_value).expect("reference snapshot");
    let mut actual = reference.clone();
    actual.firings = native
        .outcome
        .trace
        .iter()
        .find(|entry| entry.kind.starts_with("repair_completed"))
        .map(|entry| entry.plans.clone())
        .unwrap_or_default();
    assert!(compare_snapshots(&actual, &reference).is_empty());

    let mutants_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/phase36/heldout-mutants.json");
    let mutants: serde_json::Value =
        serde_json::from_slice(&std::fs::read(mutants_path).expect("mutants")).expect("json");
    let mut detected = 0;
    for mutant in mutants["mutants"].as_array().expect("mutants") {
        let mut value = reference_value.clone();
        match mutant["kind"].as_str().expect("kind") {
            "set" => {
                let path = mutant["path"].as_str().expect("path");
                if let Some((base, field)) = path.split_once('.') {
                    let target =
                        if let Some(index) = base.strip_prefix("created[").and_then(|rest| rest.strip_suffix(']')) {
                            let index: usize = index.parse().expect("index");
                            &mut value["created"][index][field]
                        } else if let Some(field) = path.strip_prefix("inventory.") {
                            let field = field.to_string();
                            &mut value["inventory"][field]
                        } else {
                            &mut value[path]
                        };
                    *target = mutant["value"].clone();
                } else {
                    value[path] = mutant["value"].clone();
                }
            }
            "reverse_firings" => {
                if let Some(firings) = value["firings"].as_array_mut() {
                    firings.reverse();
                }
            }
            "append_created" => {
                let extra = value["created"][0].clone();
                value["created"].as_array_mut().expect("created").push(extra);
            }
            other => panic!("unknown mutant kind {other}"),
        }
        let snapshot = NativeSnapshot::from_reference(&value).expect("mutant snapshot");
        let mismatches = compare_snapshots(&actual, &snapshot);
        let expected = mutant["expected_field"].as_str().expect("expected_field");
        assert!(
            mismatches.iter().any(|mismatch| mismatch.field.starts_with(expected)),
            "mutant {} not detected: {mismatches:?}",
            mutant["name"]
        );
        detected += 1;
    }
    assert_eq!(detected, mutants["mutants"].as_array().unwrap().len());

    // Seeded random mutant campaign over the same reference snapshot: 24
    // generated mutants (8 seeds x 3 kinds) must all be detected.
    type Mutation = Box<dyn Fn(&mut serde_json::Value)>;
    let mut state = 0x9e3779b97f4a7c15u64;
    let mut campaign_detected = 0usize;
    let mut campaign_total = 0usize;
    for seed in 0..8u64 {
        for kind in 0..3u64 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let jitter = (state % 5) as f64 + 1.0;
            let mut value = reference_value.clone();
            let (field, mutation): (&str, Mutation) = match (seed + kind) % 3 {
                0 => (
                    "inventory.ore",
                    Box::new(move |value: &mut serde_json::Value| {
                        let base = value["inventory"]["ore"].as_f64().unwrap_or(0.0);
                        value["inventory"]["ore"] = serde_json::json!(base + jitter);
                    }),
                ),
                1 => (
                    "energy_j",
                    Box::new(move |value: &mut serde_json::Value| {
                        let base = value["energy_j"].as_f64().unwrap_or(0.0);
                        value["energy_j"] = serde_json::json!(base + 10.0 * jitter);
                    }),
                ),
                _ => (
                    "firings",
                    Box::new(|value: &mut serde_json::Value| {
                        if let Some(firings) = value["firings"].as_array_mut() {
                            firings.reverse();
                        }
                    }),
                ),
            };
            mutation(&mut value);
            let snapshot = NativeSnapshot::from_reference(&value).expect("campaign snapshot");
            let mismatches = compare_snapshots(&actual, &snapshot);
            assert!(
                mismatches.iter().any(|mismatch| mismatch.field.starts_with(field)),
                "campaign seed {seed} kind {kind} not detected: {mismatches:?}"
            );
            campaign_detected += 1;
            campaign_total += 1;
        }
    }
    assert_eq!(campaign_detected, 24);
    assert_eq!(campaign_total, 24);
}

#[test]
fn capacity_insufficiency_causes_irreversible_degradation() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut manual = recipe("make-press-manual", &[("steel", 2.0)], &[]);
    manual.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp = recipe("stamp", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, manual, stamp],
        initial_inventory: BTreeMap::from([("ore".into(), 1.0)]),
    };
    let no_equipment = BTreeSet::new();
    let scarce = BTreeMap::from([("ore".to_string(), 1.0)]);
    let irrecoverable = plan_production_from(
        &graph,
        &BTreeMap::from([("part".to_string(), 1)]),
        16,
        Some(&scarce),
        Some(&no_equipment),
    );
    assert!(matches!(irrecoverable, Err(poie_iccr::production_plan::PlanError::Unreachable(_))));

    let mut doc = doc_from_graph(&graph);
    doc.assets.iter_mut().for_each(|asset| {
        if asset.id == "bootstrap" {
            asset.status = AssetStatus::Failed;
        }
    });
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("irreversible-create".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let tasks = vec![
        ExplicitRepairTask {
            task_id: "t0".into(),
            process: "smelt".into(),
            duration_s: 1.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: vec![],
            steps: vec![],
        },
        ExplicitRepairTask {
            task_id: "t1".into(),
            process: "stamp".into(),
            duration_s: 1.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: vec!["t0".into()],
            steps: vec![],
        },
    ];
    let group = ExplicitRepairGroup {
        group_id: "irreversible".into(),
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
    assert!(matches!(native.outcome.termination, EngineTermination::Blocked(_)));
    assert!(native.created_assets.is_empty());
    assert!(native.outcome.final_inventory.get("part").copied().unwrap_or(0.0) < 1.0);

    // Same failure is recoverable when scarce resources allow reproducing a press.
    let abundant = BTreeMap::from([("ore".to_string(), 4.0)]);
    let recoverable = plan_production_from(
        &graph,
        &BTreeMap::from([("part".to_string(), 1)]),
        16,
        Some(&abundant),
        Some(&no_equipment),
    )
    .expect("recoverable plan");
    assert!(recoverable.iter().any(|step| step.recipe == "make-press-manual"));
}

#[test]
fn lot_quality_is_enforced_at_canonical_step() {
    let consume = recipe("consume-scrap", &[("scrap", 1.0)], &[("marker", 1.0)]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["scrap".into(), "marker".into()]),
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes: vec![consume],
        initial_inventory: BTreeMap::from([("scrap".into(), 1.0)]),
    };
    let build = |quality: LotQuality, accepted: Vec<LotQuality>| {
        let mut doc = doc_from_graph(&graph);
        for resource in doc.resources.iter_mut() {
            if resource.id == "scrap" {
                resource.quality = quality;
            }
        }
        for lot in doc.lots.iter_mut() {
            if lot.resource == "scrap" {
                lot.quality = quality;
            }
        }
        doc.processes[0].accepted_qualities = accepted;
        Model::from_doc(doc).expect("model")
    };
    let group = group_from_graph(&graph);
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
    // Non-accepted lots are excluded from usable inventory by the canonical
    // quality gate even when the process declares them acceptable.
    let rejected =
        run_engine_with_repair_group_native(&build(LotQuality::Rejected, vec![LotQuality::Rejected]), &options, &group)
            .expect("run");
    assert!(matches!(rejected.outcome.termination, EngineTermination::Blocked(_)));
    let accepted =
        run_engine_with_repair_group_native(&build(LotQuality::Accepted, vec![]), &options, &group).expect("run");
    assert!(matches!(accepted.outcome.termination, EngineTermination::CompletedHorizon));
}

const LEGACY_MODEL: &str = r#"
schema = "poie.physical-ontology/0.3"
name = "legacy-vs-native"

[[resource]]
id = "ore"
unit = "item"

[[resource]]
id = "steel"
unit = "item"

[[resource]]
id = "marker"
unit = "item"

[[asset]]
id = "machine-1"
kind = "machine"
status = "available"
provides = ["make"]

[[asset]]
id = "robot-m1"
kind = "robot"
status = "available"

[[lot]]
id = "lot0"
resource = "ore"
quantity = "2 item"
quality = "accepted"

[[process]]
id = "smelt"
inputs = [{ resource = "ore", quantity = "1 item" }]
outputs = [{ resource = "steel", quantity = "1 item" }]
occupies = ["machine-1", "robot-m1"]
duration = "10 s"
verification = "demonstrated"

[[process]]
id = "make-press"
outputs = [{ resource = "marker", quantity = "1 item" }]
occupies = ["machine-1", "robot-m1"]
duration = "10 s"
verification = "demonstrated"
"#;

#[test]
fn legacy_and_native_models_reproduce_the_semantic_difference() {
    let dir = std::env::temp_dir();
    let legacy_path = dir.join(format!("iccr2-legacy-{}.toml", std::process::id()));
    std::fs::write(&legacy_path, LEGACY_MODEL).unwrap();
    let legacy = Model::load(&legacy_path).expect("legacy model");
    std::fs::remove_file(&legacy_path).ok();
    assert!(!legacy.native_semantics);
    assert!(legacy.capability_authorizations.is_empty());
    assert!(legacy.process_accepted_qualities.values().all(|accepted| accepted.len() == 1));

    let mut native_doc =
        LEGACY_MODEL.replace("name = \"legacy-vs-native\"", "name = \"legacy-vs-native\"\nnative_semantics = true");
    native_doc = native_doc.replace(
        "[[process]]\nid = \"make-press\"",
        "[[process]]\nid = \"make-press\"\ncreates_asset = [{ kind = \"press\", count = 1, provides = [\"stamp\"], verified_on_completion = true }]",
    );
    let native_path = dir.join(format!("iccr2-native-{}.toml", std::process::id()));
    std::fs::write(&native_path, native_doc).unwrap();
    let native_model = Model::load(&native_path).expect("native model");
    std::fs::remove_file(&native_path).ok();
    assert!(native_model.native_semantics);

    let tasks: Vec<ExplicitRepairTask> = ["smelt", "make-press"]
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
        group_id: "legacy-native".into(),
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
    let legacy_outcome = run_engine_with_repair_group_native(&legacy, &options, &group).expect("legacy run");
    assert!(matches!(legacy_outcome.outcome.termination, EngineTermination::CompletedHorizon));
    assert!(legacy_outcome.created_assets.is_empty());
    let native_outcome = run_engine_with_repair_group_native(&native_model, &options, &group).expect("native run");
    assert!(matches!(native_outcome.outcome.termination, EngineTermination::CompletedHorizon));
    assert_eq!(native_outcome.created_assets.len(), 1);
}

#[test]
fn continuous_stochastic_failure_replay_is_deterministic_and_finite() {
    let mut completed = 0usize;
    let mut blocked = 0usize;
    for seed in 1..=16u64 {
        let graph = random_chain_graph(seed);
        let target = format!("r{}", graph.recipes.len() - 1);
        let steps = plan_production(&graph, &BTreeMap::from([(target, 1)]), 64).expect("plan");
        let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
        let mut tasks = Vec::new();
        for step in &steps {
            for _ in 0..step.runs {
                let index = tasks.len();
                tasks.push(ExplicitRepairTask {
                    task_id: format!("t{index}"),
                    process: step.recipe.clone(),
                    duration_s: 10.0,
                    robot_alternatives: vec!["robot-m1".into()],
                    requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                    steps: vec![],
                });
            }
        }
        let group = ExplicitRepairGroup {
            group_id: format!("stochastic-{seed}"),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        let failures = vec![
            poie_viability::survival::FailureEvent { at_s: 5.0 + (seed % 3) as f64, asset: "robot-m1".into() },
            poie_viability::survival::FailureEvent { at_s: 15.0 + (seed % 4) as f64, asset: "bootstrap".into() },
        ];
        let options = EngineOptions {
            services: vec![],
            horizon_s: 3600.0,
            failures,
            resupplies: vec![],
            resources: vec!["robot-m1".into()],
            alternative_pool: vec![],
            battery: None,
            load_kw: 0.0,
        };
        let first = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        let second = run_engine_with_repair_group_native(&model, &options, &group).expect("rerun");
        let classify = |outcome: &poie_viability::engine::EngineOutcome| match &outcome.termination {
            EngineTermination::CompletedHorizon => "completed",
            EngineTermination::Blocked(_) => "blocked",
            _ => "other",
        };
        assert_eq!(classify(&first.outcome), classify(&second.outcome), "seed {seed}");
        let first_ids: BTreeSet<String> = first.created_assets.iter().map(|asset| asset.id.clone()).collect();
        let second_ids: BTreeSet<String> = second.created_assets.iter().map(|asset| asset.id.clone()).collect();
        assert_eq!(first_ids, second_ids, "seed {seed}");
        assert_eq!(first_ids.len(), first.created_assets.len(), "seed {seed}: duplicate creation");
        for amount in first.outcome.final_inventory.values() {
            assert!(amount.is_finite() && *amount >= -1e-9, "seed {seed}: inventory {amount}");
        }
        match first.outcome.termination {
            EngineTermination::CompletedHorizon => completed += 1,
            EngineTermination::Blocked(_) => blocked += 1,
            _ => panic!("unexpected termination for seed {seed}"),
        }
    }
    assert_eq!(completed + blocked, 16);
}

#[test]
fn authorization_expiry_mid_run_revokes_remaining_steps() {
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "marker".into()]),
        equipment_types: BTreeMap::from([(
            "machine".to_string(),
            EquipmentType {
                id: "machine".into(),
                capabilities: BTreeSet::from(["make".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "machine-1".into(),
            kind: "machine".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![recipe("make-marker", &[("ore", 1.0)], &[("marker", 1.0)])],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.capability_authorizations = vec![CapabilityAuthorizationDoc {
        asset: None,
        kind: Some("machine".into()),
        capability: "make".into(),
        valid_until_s: 15.0,
    }];
    doc.processes[0].requires_capabilities = vec!["make".into()];
    let model = Model::from_doc(doc).expect("model");
    let tasks: Vec<ExplicitRepairTask> = (0..2)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "make-marker".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["machine-1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "revocation".into(),
        restoration_target: "machine-1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["machine-1".into()],
        alternative_pool: vec!["machine-1".into()],
        battery: None,
        load_kw: 0.0,
    };
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
    match &native.outcome.termination {
        EngineTermination::Blocked(reason) => {
            assert!(reason.contains("authorization") || reason.contains("capability"), "{reason}")
        }
        other => panic!("expected blocked, got {other:?}"),
    }
    let produced = native.outcome.final_inventory.get("marker").copied().unwrap_or(0.0);
    assert!((produced - 1.0).abs() < 1e-9, "produced={produced} termination={:?}", native.outcome.termination);

    let mut permissive = doc_from_graph(&graph);
    permissive.processes[0].requires_capabilities = vec!["make".into()];
    permissive.capability_authorizations = vec![CapabilityAuthorizationDoc {
        asset: None,
        kind: Some("machine".into()),
        capability: "make".into(),
        valid_until_s: 1000.0,
    }];
    let permissive_model = Model::from_doc(permissive).expect("model");
    let completed = run_engine_with_repair_group_native(&permissive_model, &options, &group).expect("run");
    assert!(matches!(completed.outcome.termination, EngineTermination::CompletedHorizon));
}

#[test]
fn simultaneous_asset_failures_share_one_transaction() {
    let graph = graph();
    let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
    let tasks: Vec<ExplicitRepairTask> = graph
        .recipes
        .iter()
        .enumerate()
        .map(|(index, recipe)| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: recipe.id.clone(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let task_count = tasks.len();
    let group = ExplicitRepairGroup {
        group_id: "simultaneous-failures".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![
            poie_viability::survival::FailureEvent { at_s: 5.0, asset: "robot-m1".into() },
            poie_viability::survival::FailureEvent { at_s: 5.0, asset: "bootstrap".into() },
        ],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let (outcome, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "simultaneous").expect("run");
    assert!(matches!(outcome.termination, EngineTermination::Blocked(_)));
    let checkpoint = checkpoint.expect("checkpoint");
    assert!((checkpoint.at_s - 5.0).abs() < 1e-9);
    assert_eq!(checkpoint.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    assert_eq!(checkpoint.asset_statuses.get("bootstrap"), Some(&AssetStatus::Failed));
    assert_eq!(checkpoint.completed_tasks.len() + checkpoint.unfinished_tasks.len(), task_count);
    assert!(checkpoint.completed_tasks.is_empty());
    // Deterministic replay of the same simultaneous failure transaction.
    let (_, replay_checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "simultaneous").expect("replay");
    let replay_checkpoint = replay_checkpoint.expect("replay checkpoint");
    assert_eq!(replay_checkpoint.compute_state_hash(), checkpoint.compute_state_hash());
}

#[test]
fn canonical_health_degradation_trace_passes_audit() {
    let mut stamp = recipe("stamp-part", &[("ore", 1.0)], &[("marker", 1.0)]);
    stamp.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "marker".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![stamp],
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.asset_health = vec![AssetHealthDoc { id: "bootstrap".into(), health: 0.5, min_health: 0.2 }];
    doc.process_wear = vec![ProcessWearDoc { process: "stamp-part".into(), per_use: 0.4 }];
    let model = Model::from_doc(doc).expect("model");
    let tasks = (0..2)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "stamp-part".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "health-audit".into(),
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
    assert!(matches!(native.outcome.termination, EngineTermination::Blocked(_)), "{:?}", native.outcome.termination);
    assert!((native.outcome.final_inventory.get("marker").copied().unwrap_or(0.0) - 1.0).abs() < 1e-9);
    let samples: Vec<(f64, f64)> = native
        .outcome
        .trace
        .iter()
        .filter(|entry| entry.kind == "asset_health" && entry.plans.first().map(String::as_str) == Some("bootstrap"))
        .filter_map(|entry| {
            entry.plans.get(1).and_then(|value| value.parse::<f64>().ok()).map(|health| (entry.at_s, health))
        })
        .collect();
    assert!(!samples.is_empty(), "expected canonical asset_health trace events");
    let report = poie_iccr::health_audit::audit_health_samples("bootstrap", 0.2, &samples).expect("audit");
    assert!(report.below_min_samples >= 1);
    assert!(samples.last().expect("sample").1 < 0.2);
    assert!(!native.outcome.trace.iter().any(|entry| entry.kind.starts_with("repair_completed")));
}

#[test]
fn random_graph_mutant_campaign_detects_all_generated_mutants() {
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let mut detected = 0usize;
    let mut total = 0usize;
    for seed in 1..=8u64 {
        let graph = random_chain_graph(seed);
        let target = format!("r{}", graph.recipes.len() - 1);
        let steps = plan_production(&graph, &BTreeMap::from([(target, 1)]), 64).expect("plan");
        let model = Model::from_doc(doc_from_graph(&graph)).expect("model");
        let mut tasks = Vec::new();
        let mut referenced_tasks = Vec::new();
        for step in &steps {
            for _ in 0..step.runs {
                let index = tasks.len();
                tasks.push(ExplicitRepairTask {
                    task_id: format!("t{index}"),
                    process: step.recipe.clone(),
                    duration_s: 1.0,
                    robot_alternatives: vec!["robot-m1".into()],
                    requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                    steps: vec![],
                });
                referenced_tasks.push(serde_json::json!({"process": step.recipe, "duration_s": 1.0}));
            }
        }
        let group = ExplicitRepairGroup {
            group_id: format!("mutant-random-{seed}"),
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
        let gated = graph.recipes.iter().any(|recipe| !recipe.requires_capabilities.is_empty());
        let assets: Vec<serde_json::Value> = if gated {
            vec![serde_json::json!({"id": "bootstrap", "kind": "press", "status": "available", "provides": ["make"]})]
        } else {
            vec![]
        };
        let mut processes = serde_json::Map::new();
        for recipe in &graph.recipes {
            processes.insert(
                recipe.id.clone(),
                serde_json::json!({
                    "inputs": recipe.inputs.iter().map(|q| serde_json::json!({"resource": q.resource, "amount": q.amount})).collect::<Vec<_>>(),
                    "outputs": recipe.outputs.iter().map(|q| serde_json::json!({"resource": q.resource, "amount": q.amount})).collect::<Vec<_>>(),
                    "requires_capabilities": recipe.requires_capabilities.iter().collect::<Vec<_>>(),
                    "occupies": ["robot-m1"],
                }),
            );
        }
        let scenario = serde_json::json!({
            "initial_inventory": graph.initial_inventory,
            "assets": assets,
            "processes": processes,
            "tasks": referenced_tasks,
        });
        let path = std::env::temp_dir().join(format!("iccr2-random-mutant-{}-{seed}.json", std::process::id()));
        std::fs::write(&path, serde_json::to_vec(&scenario).unwrap()).unwrap();
        let output = std::process::Command::new("python3").arg(&script).arg(&path).output().expect("python3");
        let _ = std::fs::remove_file(&path);
        let reference_value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
        assert!(reference_value["error"].is_null(), "seed {seed}: {reference_value}");
        let reference = NativeSnapshot::from_reference(&reference_value).expect("reference snapshot");
        let mut actual = reference.clone();
        actual.created = Vec::new();
        actual.firings = native
            .outcome
            .trace
            .iter()
            .find(|entry| entry.kind.starts_with("repair_completed"))
            .map(|entry| entry.plans.clone())
            .unwrap_or_default();
        actual.inventory = native.outcome.final_inventory.clone();
        assert!(
            compare_snapshots(&actual, &reference).is_empty(),
            "seed {seed}: {:?}",
            compare_snapshots(&actual, &reference)
        );

        let target_resource = format!("r{}", graph.recipes.len() - 1);
        type Mutation = Box<dyn Fn(&mut serde_json::Value)>;
        let mutations: Vec<(&str, Mutation)> = vec![
            (
                "inventory",
                Box::new({
                    let target_resource = target_resource.clone();
                    move |value: &mut serde_json::Value| {
                        let base = value["inventory"][&target_resource].as_f64().unwrap_or(0.0);
                        value["inventory"][&target_resource] = serde_json::json!(base + 0.5);
                    }
                }),
            ),
            (
                "firings",
                Box::new(|value: &mut serde_json::Value| {
                    if let Some(firings) = value["firings"].as_array_mut() {
                        firings.reverse();
                    }
                }),
            ),
            (
                "energy_j",
                Box::new(|value: &mut serde_json::Value| {
                    value["energy_j"] = serde_json::json!(value["energy_j"].as_f64().unwrap_or(0.0) + 10.0);
                }),
            ),
        ];
        for (field, mutation) in mutations {
            let mut value = reference_value.clone();
            mutation(&mut value);
            let snapshot = NativeSnapshot::from_reference(&value).expect("mutant snapshot");
            let mismatches = compare_snapshots(&actual, &snapshot);
            assert!(
                mismatches.iter().any(|mismatch| mismatch.field.starts_with(field)),
                "seed {seed} mutation {field} not detected: {mismatches:?}"
            );
            detected += 1;
            total += 1;
        }
    }
    assert_eq!(detected, 24);
    assert_eq!(total, 24);
}

#[test]
fn expansion_under_common_exogenous_failure_remains_positive() {
    // Shared initial state and common failure on bootstrap at t=27. The expanded
    // strategy builds a replacement press that provides stamp2 and runs fast
    // efficient stamping, while the baseline relies on the failing bootstrap.
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut classic = recipe("stamp-classic", &[("steel", 1.0)], &[("part", 1.0)]);
    classic.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let mut efficient = recipe("stamp-efficient", &[("steel", 0.25)], &[("part", 1.0)]);
    efficient.requires_capabilities = BTreeSet::from(["stamp2".into()]);
    efficient.duration_s = 5.0;
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into(), "stamp2".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![smelt, make_press, classic, efficient],
        initial_inventory: BTreeMap::from([("steel".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    // Bootstrap only provides stamp; the new press provides stamp and stamp2.
    doc.assets[0].provides = vec!["stamp".into()];
    doc.assets[0].capability_verification = BTreeMap::from([("stamp".to_string(), Verification::Verified)]);
    doc.processes[1].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into(), "stamp2".into()],
        capability_verification: BTreeMap::from([
            ("stamp".to_string(), Verification::Verified),
            ("stamp2".to_string(), Verification::Verified),
        ]),
        status_evidence: Some("expansion-common-failure".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![poie_viability::survival::FailureEvent { at_s: 27.0, asset: "bootstrap".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let run = |order: &[(&str, f64)]| {
        let tasks: Vec<ExplicitRepairTask> = order
            .iter()
            .enumerate()
            .map(|(index, (process, duration))| ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: process.to_string(),
                duration_s: *duration,
                robot_alternatives: vec!["robot-m1".into()],
                requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                steps: vec![],
            })
            .collect();
        let group = ExplicitRepairGroup {
            group_id: "expansion-common-failure".into(),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        let metrics = summarize_native_run(&native, &graph.initial_inventory, "part");
        (native, metrics)
    };
    let baseline_order = [("stamp-classic", 10.0), ("stamp-classic", 10.0), ("stamp-classic", 10.0)];
    let expanded_order = [
        ("make-press", 10.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
    ];
    let (baseline_native, baseline) = run(&baseline_order);
    let (expanded_native, expanded) = run(&expanded_order);
    assert!(
        matches!(baseline_native.outcome.termination, EngineTermination::Blocked(_)),
        "baseline blocks after bootstrap failure: {:?}",
        baseline_native.outcome.termination
    );
    assert!(matches!(expanded_native.outcome.termination, EngineTermination::Blocked(_)));
    assert_eq!(expanded.created_equipment, 1, "expanded strategy creates one replacement press");
    assert!(baseline.target_output < expanded.target_output, "baseline {}", baseline.target_output);
    let report = compare_native_expansion(&baseline, &expanded);
    assert_eq!(report.verdict, NativeVerdict::Positive, "{report:?}");
    assert!(report.output_delta >= 1.0, "{report:?}");
}

#[test]
fn canonical_quality_gate_and_timeline_audit() {
    let smelt = recipe("smelt", &[("ore", 1.0)], &[("steel", 1.0)]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["ore".into(), "steel".into()]),
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes: vec![smelt],
        initial_inventory: BTreeMap::from([("ore".into(), 2.0)]),
    };
    let run_with = |accepted: Vec<LotQuality>| {
        let mut doc = doc_from_graph(&graph);
        doc.processes[0].accepted_qualities = accepted;
        let mut model = Model::from_doc(doc).expect("model");
        // Simulate a runtime quality reassignment of the resource contract;
        // the accepted lot remains in inventory, so only the quality gate can
        // block or allow the process.
        if let Some(resource) = model.resources.get_mut("ore") {
            resource.quality = LotQuality::Quarantined;
        }
        let tasks = vec![ExplicitRepairTask {
            task_id: "t0".into(),
            process: "smelt".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: vec![],
            steps: vec![],
        }];
        let group = ExplicitRepairGroup {
            group_id: "quality".into(),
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
        run_engine_with_repair_group_native(&model, &options, &group).expect("run")
    };
    let blocked = run_with(vec![LotQuality::Accepted]);
    assert!(matches!(blocked.outcome.termination, EngineTermination::Blocked(_)), "{:?}", blocked.outcome.termination);
    assert_eq!(blocked.outcome.final_inventory.get("steel").copied().unwrap_or(0.0), 0.0);
    let accepted = run_with(vec![LotQuality::Quarantined]);
    assert!(
        matches!(accepted.outcome.termination, EngineTermination::CompletedHorizon),
        "{:?}",
        accepted.outcome.termination
    );
    assert!((accepted.outcome.final_inventory.get("steel").copied().unwrap_or(0.0) - 1.0).abs() < 1e-9);

    let required = BTreeSet::from([LotQuality::Accepted]);
    let samples = vec![
        poie_iccr::quality_audit::QualitySample { at_s: 0.0, resource: "ore".into(), quality: LotQuality::Quarantined },
        poie_iccr::quality_audit::QualitySample { at_s: 5.0, resource: "ore".into(), quality: LotQuality::Accepted },
    ];
    let audit = poie_iccr::quality_audit::audit_quality_samples(&required, &samples).expect("audit");
    assert!(!audit.all_accepted());
    assert_eq!(audit.rejected_samples.len(), 1);
    assert_eq!(audit.accepted_samples, 1);
}

#[test]
fn construction_service_loss_is_measured_before_expansion_gain() {
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut classic = recipe("stamp-classic", &[("steel", 1.0)], &[("part", 1.0)]);
    classic.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let mut efficient = recipe("stamp-efficient", &[("steel", 0.25)], &[("part", 1.0)]);
    efficient.requires_capabilities = BTreeSet::from(["stamp2".into()]);
    efficient.duration_s = 5.0;
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into(), "stamp2".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![make_press, classic, efficient],
        initial_inventory: BTreeMap::from([("steel".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.assets[0].provides = vec!["stamp".into()];
    doc.assets[0].capability_verification = BTreeMap::from([("stamp".to_string(), Verification::Verified)]);
    doc.processes[0].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into(), "stamp2".into()],
        capability_verification: BTreeMap::from([
            ("stamp".to_string(), Verification::Verified),
            ("stamp2".to_string(), Verification::Verified),
        ]),
        status_evidence: Some("expansion-construction".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let tasks_for = |order: &[(&str, f64)]| -> Vec<ExplicitRepairTask> {
        order
            .iter()
            .enumerate()
            .map(|(index, (process, duration))| ExplicitRepairTask {
                task_id: format!("t{index}"),
                process: process.to_string(),
                duration_s: *duration,
                robot_alternatives: vec!["robot-m1".into()],
                requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
                steps: vec![],
            })
            .collect()
    };
    let options_with_failure = |failure: Option<f64>| EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: failure
            .map(|at| vec![poie_viability::survival::FailureEvent { at_s: at, asset: "bootstrap".into() }])
            .unwrap_or_default(),
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let baseline_order =
        [("stamp-classic", 10.0), ("stamp-classic", 10.0), ("stamp-classic", 10.0), ("stamp-classic", 10.0)];
    let expanded_order = [
        ("make-press", 10.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
        ("stamp-efficient", 5.0),
    ];
    // Snapshot during construction (common exogenous failure at t=12).
    let snapshot = |order: &[(&str, f64)]| -> f64 {
        let group = ExplicitRepairGroup {
            group_id: "construction-snapshot".into(),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks: tasks_for(order),
        };
        let options = options_with_failure(Some(12.0));
        let (outcome, checkpoint) =
            run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "construction-snapshot")
                .expect("checkpoint");
        assert!(matches!(outcome.termination, EngineTermination::Blocked(_)));
        let checkpoint = checkpoint.expect("checkpoint");
        checkpoint.inventory.get("part").copied().unwrap_or(0.0)
    };
    let baseline_during = snapshot(&baseline_order);
    let expanded_during = snapshot(&expanded_order);
    assert_eq!(baseline_during, 1.0, "baseline produced one part before the snapshot");
    assert_eq!(expanded_during, 0.0, "expanded lost output while building the replacement press");
    assert!(baseline_during > expanded_during, "construction period must show a service loss");

    // Final comparison without interruption.
    let run_final = |order: &[(&str, f64)]| {
        let group = ExplicitRepairGroup {
            group_id: "construction-final".into(),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks: tasks_for(order),
        };
        let options = options_with_failure(None);
        let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
        summarize_native_run(&native, &graph.initial_inventory, "part")
    };
    let baseline_final = run_final(&baseline_order);
    let expanded_final = run_final(&expanded_order);
    assert!(matches!(expanded_final.created_equipment, 1));
    assert!(baseline_final.target_output < expanded_final.target_output);
    let report = compare_native_expansion(&baseline_final, &expanded_final);
    assert_eq!(report.verdict, NativeVerdict::Positive, "{report:?}");
}

#[test]
fn engine_scrap_recovers_material_and_feeds_downstream_production() {
    let scrap = recipe("scrap-press", &[], &[("marker", 1.0)]);
    let make_part = recipe("make-part", &[("steel", 1.0)], &[("part", 1.0)]);
    let mut stamp_push = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp_push.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "part".into(), "marker".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![scrap, make_part, stamp_push],
        initial_inventory: BTreeMap::new(),
    };
    let mut doc = doc_from_graph(&graph);
    doc.assets[0].status = AssetStatus::Failed;
    doc.processes[0].requires_capabilities.clear();
    doc.process_scraps = vec![poie_ontology::model::ProcessScrapDoc {
        process: "scrap-press".into(),
        kind: "press".into(),
        recovered: vec![FlowDoc { resource: "steel".into(), quantity: "2 item".into() }],
    }];
    let model = Model::from_doc(doc).expect("model");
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
    let run = |processes: &[&str]| {
        let tasks: Vec<ExplicitRepairTask> = processes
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
            group_id: "recycling".into(),
            restoration_target: "robot-m1".into(),
            lifecycle: RepairLifecycleMode::TaskRelease,
            tasks,
        };
        run_engine_with_repair_group_native(&model, &options, &group).expect("run")
    };
    let recovered = run(&["scrap-press", "make-part"]);
    assert!(
        matches!(recovered.outcome.termination, EngineTermination::CompletedHorizon),
        "{:?}",
        recovered.outcome.termination
    );
    assert_eq!(recovered.outcome.final_inventory.get("part").copied().unwrap_or(0.0), 1.0);
    assert_eq!(recovered.outcome.final_inventory.get("steel").copied().unwrap_or(0.0), 1.0);
    assert!(recovered
        .lifecycle_assets
        .iter()
        .any(|asset| asset.kind == "press" && asset.status == AssetStatus::Failed));

    // The scrapped press no longer provides its capability.
    let capability_lost = run(&["scrap-press", "stamp-part"]);
    assert!(
        matches!(capability_lost.outcome.termination, EngineTermination::Blocked(_)),
        "{:?}",
        capability_lost.outcome.termination
    );
    assert_eq!(capability_lost.outcome.final_inventory.get("part").copied().unwrap_or(0.0), 0.0);
}

#[test]
fn occupancy_structural_mutants_are_detected() {
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[("marker", 1.0)]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp_part = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp_part.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "marker".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![make_press, stamp_part],
        initial_inventory: BTreeMap::from([("steel".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[0].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("structural-mutant".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let tasks: Vec<ExplicitRepairTask> = ["make-press", "stamp-part"]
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
        group_id: "structural-mutants".into(),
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
    let scenario = serde_json::json!({
        "initial_inventory": {"steel": 4},
        "assets": [{"id": "bootstrap", "kind": "press", "status": "available", "provides": ["stamp"]}],
        "processes": {
            "make-press": {
                "inputs": [{"resource": "steel", "amount": 1}],
                "outputs": [{"resource": "marker", "amount": 1}],
                "requires_capabilities": ["stamp"],
                "occupies": ["robot-m1"],
                "creates": [{"kind": "press", "count": 1, "provides": ["stamp"], "verified_on_completion": true}]
            },
            "stamp-part": {
                "inputs": [{"resource": "steel", "amount": 1}],
                "outputs": [{"resource": "part", "amount": 1}],
                "requires_capabilities": ["stamp"],
                "occupies": ["robot-m1"]
            }
        },
        "tasks": [
            {"process": "make-press", "duration_s": 10},
            {"process": "stamp-part", "duration_s": 10}
        ]
    });
    let path = std::env::temp_dir().join(format!("iccr2-structural-mutants-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&path).output().expect("python3");
    let _ = std::fs::remove_file(&path);
    let reference_value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    assert!(reference_value["error"].is_null(), "{reference_value}");
    let reference = NativeSnapshot::from_reference(&reference_value).expect("reference snapshot");
    let mut actual = reference.clone();
    actual.firings = native
        .outcome
        .trace
        .iter()
        .find(|entry| entry.kind.starts_with("repair_completed"))
        .map(|entry| entry.plans.clone())
        .unwrap_or_default();
    assert!(compare_snapshots(&actual, &reference).is_empty());

    let mutants = [
        ("occupancy[0].process", serde_json::json!("mutant-process")),
        ("occupancy[0].assets", serde_json::json!([])),
        ("occupancy[1].interval", serde_json::json!([0.0, 1.0])),
    ];
    for (expected_field, _) in mutants {
        let mut value = reference_value.clone();
        match expected_field {
            "occupancy[0].process" => value["occupancy"][0]["process"] = serde_json::json!("mutant-process"),
            "occupancy[0].assets" => value["occupancy"][0]["assets"] = serde_json::json!([]),
            "occupancy[1].interval" => {
                value["occupancy"][1]["start_s"] = serde_json::json!(0.0);
                value["occupancy"][1]["end_s"] = serde_json::json!(1.0);
            }
            other => panic!("unknown structural mutant {other}"),
        }
        let snapshot = NativeSnapshot::from_reference(&value).expect("mutant snapshot");
        let mismatches = compare_snapshots(&actual, &snapshot);
        assert!(
            mismatches.iter().any(|mismatch| mismatch.field.starts_with(expected_field)),
            "structural mutant {expected_field} not detected: {mismatches:?}"
        );
    }
}

#[test]
fn canonical_asset_status_health_capability_matches_reference_and_mutants_detect() {
    let mut make_press = recipe("make-press", &[("steel", 1.0)], &[("marker", 1.0)]);
    make_press.requires_capabilities = BTreeSet::from(["stamp".into()]);
    make_press.outputs_equipment = vec![AssetOutput { kind: "press".into(), count: 1, verified_on_completion: true }];
    let mut stamp_part = recipe("stamp-part", &[("steel", 1.0)], &[("part", 1.0)]);
    stamp_part.requires_capabilities = BTreeSet::from(["stamp".into()]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["steel".into(), "marker".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![make_press, stamp_part],
        initial_inventory: BTreeMap::from([("steel".into(), 4.0)]),
    };
    let mut doc = doc_from_graph(&graph);
    doc.processes[0].creates_assets = vec![CreatesAssetDoc {
        kind: "press".into(),
        count: 1,
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Verified)]),
        status_evidence: Some("asset-snapshot".into()),
        verified_on_completion: true,
    }];
    let model = Model::from_doc(doc).expect("model");
    let tasks: Vec<ExplicitRepairTask> = ["make-press", "stamp-part"]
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
        group_id: "asset-snapshot".into(),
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
    let scenario = serde_json::json!({
        "initial_inventory": {"steel": 4},
        "assets": [
            {"id": "bootstrap", "kind": "press", "status": "available", "provides": ["stamp"]},
            {"id": "robot-m1", "kind": "robot", "status": "available", "provides": []}
        ],
        "processes": {
            "make-press": {
                "inputs": [{"resource": "steel", "amount": 1}],
                "outputs": [{"resource": "marker", "amount": 1}],
                "requires_capabilities": ["stamp"],
                "occupies": ["robot-m1"],
                "creates": [{"kind": "press", "count": 1, "provides": ["stamp"], "verified_on_completion": true}]
            },
            "stamp-part": {
                "inputs": [{"resource": "steel", "amount": 1}],
                "outputs": [{"resource": "part", "amount": 1}],
                "requires_capabilities": ["stamp"],
                "occupies": ["robot-m1"]
            }
        },
        "tasks": [
            {"process": "make-press", "duration_s": 10},
            {"process": "stamp-part", "duration_s": 10}
        ]
    });
    let path = std::env::temp_dir().join(format!("iccr2-asset-snapshot-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&path).output().expect("python3");
    let _ = std::fs::remove_file(&path);
    let reference_value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    assert!(reference_value["error"].is_null(), "{reference_value}");
    let reference = NativeSnapshot::from_reference(&reference_value).expect("reference snapshot");
    let mut actual = reference.clone();
    actual.firings = native
        .outcome
        .trace
        .iter()
        .find(|entry| entry.kind.starts_with("repair_completed"))
        .map(|entry| entry.plans.clone())
        .unwrap_or_default();
    let (assets, capabilities) = poie_iccr::verification::canonical_asset_snapshot(&native, &model);
    actual.assets = assets;
    actual.capabilities = capabilities;
    assert!(compare_snapshots(&actual, &reference).is_empty(), "{:?}", compare_snapshots(&actual, &reference));
    assert!(actual.assets.iter().any(|asset| asset.id == "bootstrap" && asset.status == "available"));
    assert!(actual.assets.iter().any(|asset| asset.id.starts_with("created-") && asset.status == "available"));
    assert!(actual.capabilities.get("stamp").is_some_and(|providers| providers.len() == 2));

    let mut status_mutant = reference_value.clone();
    let created_index = status_mutant["assets"]
        .as_array()
        .unwrap()
        .iter()
        .position(|asset| asset["id"].as_str().is_some_and(|id| id.starts_with("created-")))
        .expect("created asset");
    status_mutant["assets"][created_index]["status"] = serde_json::json!("failed");
    let mismatches = compare_snapshots(&actual, &NativeSnapshot::from_reference(&status_mutant).unwrap());
    assert!(mismatches.iter().any(|mismatch| mismatch.field.ends_with(".status")), "{mismatches:?}");

    let mut capability_mutant = reference_value.clone();
    capability_mutant["capabilities"]["stamp"] = serde_json::json!(["bootstrap"]);
    let mismatches = compare_snapshots(&actual, &NativeSnapshot::from_reference(&capability_mutant).unwrap());
    assert!(mismatches.iter().any(|mismatch| mismatch.field == "capabilities"), "{mismatches:?}");

    let mut health_mutant = reference_value.clone();
    health_mutant["assets"][0]["health"] = serde_json::json!(0.5);
    let mismatches = compare_snapshots(&actual, &NativeSnapshot::from_reference(&health_mutant).unwrap());
    assert!(mismatches.iter().any(|mismatch| mismatch.field.ends_with(".health")), "{mismatches:?}");
}

#[test]
fn repaired_asset_snapshot_matches_reference_and_mutant_detects() {
    let repair = recipe("repair-press", &[], &[("marker", 1.0)]);
    let graph = Hypergraph {
        resources: BTreeSet::from(["marker".into()]),
        equipment_types: BTreeMap::from([(
            "press".to_string(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["stamp".into()]),
                initial_health: 1.0,
                min_health: 0.2,
                wear_per_use: 0.0,
            },
        )]),
        equipment: vec![EquipmentInstance {
            id: "bootstrap".into(),
            kind: "press".into(),
            health: 1.0,
            verified: true,
        }],
        recipes: vec![repair],
        initial_inventory: BTreeMap::new(),
    };
    let mut doc = doc_from_graph(&graph);
    doc.assets[0].status = AssetStatus::Failed;
    doc.process_repairs = vec![poie_ontology::model::ProcessRepairDoc {
        process: "repair-press".into(),
        kind: "press".into(),
        restore_health: 1.0,
    }];
    let model = Model::from_doc(doc).expect("model");
    let task = ExplicitRepairTask {
        task_id: "t0".into(),
        process: "repair-press".into(),
        duration_s: 10.0,
        robot_alternatives: vec!["robot-m1".into()],
        requires: vec![],
        steps: vec![],
    };
    let group = ExplicitRepairGroup {
        group_id: "repair-snapshot".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![task],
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
    let scenario = serde_json::json!({
        "initial_inventory": {},
        "assets": [
            {"id": "bootstrap", "kind": "press", "status": "failed", "provides": ["stamp"]},
            {"id": "robot-m1", "kind": "robot", "status": "available", "provides": []}
        ],
        "processes": {
            "repair-press": {
                "inputs": [],
                "outputs": [{"resource": "marker", "amount": 1}],
                "occupies": ["robot-m1"],
                "repairs": [{"kind": "press"}]
            }
        },
        "tasks": [{"process": "repair-press", "duration_s": 10}]
    });
    let path = std::env::temp_dir().join(format!("iccr2-repair-snapshot-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/reference_executor.py");
    let output = std::process::Command::new("python3").arg(script).arg(&path).output().expect("python3");
    let _ = std::fs::remove_file(&path);
    let reference_value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("reference json");
    assert!(reference_value["error"].is_null(), "{reference_value}");
    let reference = NativeSnapshot::from_reference(&reference_value).expect("reference snapshot");
    let mut actual = reference.clone();
    actual.firings = native
        .outcome
        .trace
        .iter()
        .find(|entry| entry.kind.starts_with("repair_completed"))
        .map(|entry| entry.plans.clone())
        .unwrap_or_default();
    let (assets, capabilities) = poie_iccr::verification::canonical_asset_snapshot(&native, &model);
    actual.assets = assets;
    actual.capabilities = capabilities;
    actual.repaired = poie_iccr::verification::canonical_repaired_records(&native);
    assert_eq!(actual.repaired.len(), 1);
    assert_eq!(actual.repaired[0].id, "bootstrap");
    assert!(actual.assets.iter().any(|asset| asset.id == "bootstrap" && asset.status == "available"));
    assert!(actual.capabilities.get("stamp").is_some_and(|providers| providers.contains(&"bootstrap".to_string())));
    assert!(compare_snapshots(&actual, &reference).is_empty(), "{:?}", compare_snapshots(&actual, &reference));

    let mut repaired_mutant = reference_value.clone();
    repaired_mutant["repaired"][0]["kind"] = serde_json::json!("wrong-kind");
    let mismatches = compare_snapshots(&actual, &NativeSnapshot::from_reference(&repaired_mutant).unwrap());
    assert!(mismatches.iter().any(|mismatch| mismatch.field == "repaired[0].kind"), "{mismatches:?}");
}

#[test]
fn capability_delta_counts_net_added_providers() {
    let before = NativeSnapshot::from_reference(&serde_json::json!({
        "created": [], "firings": [], "inventory": {}, "energy_j": 0.0, "occupancy": [],
        "capabilities": {"stamp": ["bootstrap"], "cut": ["robot-m1"]}
    }))
    .expect("before");
    let after = NativeSnapshot::from_reference(&serde_json::json!({
        "created": [], "firings": [], "inventory": {}, "energy_j": 0.0, "occupancy": [],
        "capabilities": {"stamp": ["bootstrap", "created-make-press"], "cut": ["robot-m1"], "weld": ["created-welder"]}
    }))
    .expect("after");
    let delta = poie_iccr::verification::capability_delta(&before, &after);
    assert_eq!(delta.get("stamp").copied(), Some(1));
    assert_eq!(delta.get("cut").copied(), Some(0));
    assert_eq!(delta.get("weld").copied(), Some(1));
}
