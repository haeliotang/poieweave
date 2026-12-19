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
    if let Ok(amount) = run(false) {
        assert!(amount < 1.0, "without press the target must not be produced, got {amount}");
    }
}

fn hypergraph_from_witness(
    problem: &CapacityProblem,
    added: &[String],
    _steps: &[String],
) -> Result<Hypergraph, String> {
    let mut resources: BTreeSet<String> = problem.initial_inventory.keys().cloned().collect();
    resources.extend(problem.targets.keys().cloned());
    for recipe in &problem.recipes {
        resources.extend(recipe.inputs.keys().cloned());
        resources.extend(recipe.outputs.keys().cloned());
    }
    let mut kinds: BTreeSet<String> = problem.initial_equipment.keys().cloned().collect();
    kinds.extend(added.iter().cloned());
    for recipe in &problem.recipes {
        kinds.extend(recipe.equipment_requirement.keys().cloned());
    }
    let mut equipment_types = BTreeMap::new();
    for kind in &kinds {
        equipment_types.insert(
            kind.clone(),
            EquipmentType {
                id: kind.clone(),
                capabilities: BTreeSet::from([format!("cap-{kind}")]),
                initial_health: 1.0,
                min_health: 0.0,
                wear_per_use: 0.0,
            },
        );
    }
    let mut equipment = Vec::new();
    for (kind, count) in &problem.initial_equipment {
        for index in 0..*count {
            equipment.push(EquipmentInstance {
                id: format!("{kind}-seed-{index}"),
                kind: kind.clone(),
                health: 1.0,
                verified: true,
            });
        }
    }
    for (index, kind) in added.iter().enumerate() {
        equipment.push(EquipmentInstance {
            id: format!("{kind}-added-{index}"),
            kind: kind.clone(),
            health: 1.0,
            verified: true,
        });
    }
    let recipes: Vec<Recipe> = problem
        .recipes
        .iter()
        .map(|recipe| Recipe {
            id: recipe.id.clone(),
            inputs: recipe.inputs.iter().map(|(r, n)| Quantity { resource: r.clone(), amount: *n as f64 }).collect(),
            outputs: recipe.outputs.iter().map(|(r, n)| Quantity { resource: r.clone(), amount: *n as f64 }).collect(),
            outputs_equipment: vec![],
            requires_capabilities: recipe
                .equipment_requirement
                .keys()
                .map(|kind| format!("cap-{kind}"))
                .chain(recipe.requires_capabilities.iter().cloned())
                .collect(),
            requires_equipment: vec![],
            duration_s: recipe.duration_s,
            energy_j: recipe.energy_j,
            waste: vec![],
            verified: true,
        })
        .collect();
    let initial_inventory: BTreeMap<String, f64> =
        problem.initial_inventory.iter().map(|(r, n)| (r.clone(), *n as f64)).collect();
    Ok(Hypergraph { resources, equipment_types, equipment, recipes, initial_inventory })
}

fn run_canonical_witness(
    problem: &CapacityProblem,
    added: &[String],
    steps: &[String],
) -> Result<BTreeMap<String, f64>, String> {
    let graph = hypergraph_from_witness(problem, added, steps)?;
    let model = model_from_graph(&graph).map_err(|error| format!("{error:?}"))?;
    let mut total_duration = 0.0;
    let tasks: Vec<ExplicitRepairTask> = steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let recipe = problem.recipes.iter().find(|r| &r.id == step).expect("step recipe");
            total_duration += recipe.duration_s;
            ExplicitRepairTask {
                task_id: format!("s{index}"),
                process: step.clone(),
                duration_s: recipe.duration_s,
                robot_alternatives: vec!["robot-m1".into()],
                requires: if index == 0 { vec![] } else { vec![format!("s{}", index - 1)] },
                steps: vec![],
            }
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "seed-bridge-all".into(),
        restoration_target: "robot-m1".into(),
        tasks,
        lifecycle: RepairLifecycleMode::TaskRelease,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: total_duration + 60.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    run_engine_with_repair_group(&model, &options, &group)
        .map(|outcome| outcome.final_inventory)
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn all_feasible_corpus_seeds_execute_witness_via_canonical_engine() {
    let corpus = poie_iccr::seed_search::small_instance_corpus();
    let optional = vec!["press-a".to_string(), "press-b".to_string(), "press-c".to_string()];
    let mut feasible = 0usize;
    let mut infeasible = 0usize;
    for (case, problem) in corpus.iter().enumerate() {
        let found = minimum_equipment_seed(problem, &optional, 100_000).unwrap();
        match found.status {
            SeedStatus::ProvenMinimal | SeedStatus::Feasible => {
                let added = found.added_equipment.clone().unwrap();
                let steps = found.steps.clone().unwrap();
                let final_inventory = run_canonical_witness(problem, &added, &steps)
                    .unwrap_or_else(|error| panic!("case {case}: canonical witness failed: {error}"));
                for (resource, need) in &problem.targets {
                    let got = final_inventory.get(resource).copied().unwrap_or(0.0);
                    assert!(got + 1e-9 >= *need as f64, "case {case}: target {resource} got {got}");
                }
                feasible += 1;
            }
            SeedStatus::Infeasible => infeasible += 1,
            SeedStatus::SearchLimit => panic!("case {case}: unexpected search limit"),
        }
    }
    assert!(feasible > 0 && infeasible > 0, "{feasible}/{infeasible}");
    eprintln!("canonical witness corpus: {feasible} feasible, {infeasible} infeasible");
}
