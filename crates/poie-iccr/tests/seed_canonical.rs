// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bridge a minimal Gate 2 seed witness to the canonical engine: the searched
//! press seed enables actual `part` production; removing press blocks it.

use poie_iccr::capacity_exact::{CapacityProblem, CapacityRecipe};
use poie_iccr::expansion_integration::model_from_graph;
use poie_iccr::model::{EquipmentInstance, EquipmentType, Hypergraph, Quantity, Recipe};
use poie_iccr::seed_search::{minimum_equipment_seed, SeedStatus};
use poie_viability::engine::{
    run_engine_with_repair_group, EngineOptions, ExplicitRepairGroup, ExplicitRepairTask, RepairLifecycleMode,
};
use std::collections::{BTreeMap, BTreeSet};

fn capacity_problem() -> CapacityProblem {
    let recipe = CapacityRecipe {
        id: "make-part".into(),
        inputs: BTreeMap::from([("iron".into(), 1)]),
        outputs: BTreeMap::from([("part".into(), 1)]),
        equipment_requirement: BTreeMap::from([("press".into(), 1)]),
        equipment_output: BTreeMap::new(),
        grants_capabilities: BTreeSet::new(),
        requires_capabilities: BTreeSet::new(),
        energy_j: 1.0,
        duration_s: 1.0,
    };
    CapacityProblem {
        initial_inventory: BTreeMap::from([("iron".into(), 1)]),
        initial_equipment: BTreeMap::new(),
        initial_capabilities: BTreeSet::new(),
        targets: BTreeMap::from([("part".into(), 1)]),
        recipes: vec![recipe],
        energy_budget: None,
        equipment_capabilities: BTreeMap::new(),
    }
}

fn graph(with_press: bool) -> Hypergraph {
    let recipe = Recipe {
        id: "make-part".into(),
        inputs: vec![Quantity { resource: "iron".into(), amount: 1.0 }],
        outputs: vec![Quantity { resource: "part".into(), amount: 1.0 }],
        outputs_equipment: vec![],
        requires_capabilities: BTreeSet::from(["press-capability".into()]),
        requires_equipment: vec![],
        duration_s: 1.0,
        energy_j: 1.0,
        waste: vec![],
        verified: true,
    };
    let mut equipment = Vec::new();
    if with_press {
        equipment.push(EquipmentInstance { id: "press-1".into(), kind: "press".into(), health: 1.0, verified: true });
    }
    Hypergraph {
        resources: BTreeSet::from(["iron".into(), "part".into()]),
        equipment_types: BTreeMap::from([(
            "press".into(),
            EquipmentType {
                id: "press".into(),
                capabilities: BTreeSet::from(["press-capability".into()]),
                initial_health: 1.0,
                min_health: 0.0,
                wear_per_use: 0.0,
            },
        )]),
        equipment,
        recipes: vec![recipe],
        initial_inventory: BTreeMap::from([("iron".into(), 1.0)]),
    }
}

fn run(with_press: bool) -> Result<f64, String> {
    let model = model_from_graph(&graph(with_press)).map_err(|error| format!("{error:?}"))?;
    let group = ExplicitRepairGroup {
        group_id: "seed-bridge".into(),
        restoration_target: "robot-m1".into(),
        tasks: vec![ExplicitRepairTask {
            task_id: "t0".into(),
            process: "make-part".into(),
            duration_s: 1.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: vec![],
            steps: vec![],
        }],
        lifecycle: RepairLifecycleMode::TaskRelease,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 60.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    run_engine_with_repair_group(&model, &options, &group)
        .map(|outcome| outcome.final_inventory.get("part").copied().unwrap_or(0.0))
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn seed_press_witness_enables_canonical_engine_production() {
    let problem = capacity_problem();
    let found = minimum_equipment_seed(&problem, &["press".to_string()], 1000).unwrap();
    assert_eq!(found.status, SeedStatus::ProvenMinimal);
    let seed = found.added_equipment.clone().unwrap();
    assert_eq!(seed, vec!["press".to_string()]);
    assert_eq!(found.steps, Some(vec!["make-part".to_string()]));
    let produced = run(true).expect("canonical engine should execute the seeded process");
    assert!(produced >= 1.0, "press seed must produce part, got {produced}");
    let without = run(false);
    match without {
        Ok(amount) => assert!(amount < 1.0, "without press the target must not be produced, got {amount}"),
        Err(_) => {}
    }
}
