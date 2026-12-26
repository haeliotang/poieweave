// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! On the fragment both engines express (discrete recipes, durable tools, no
//! wear) the successor kernel and the certificate-frozen legacy engine must
//! leave identical inventories for every feasible Gate 2 corpus witness.

use poie_evolution::kernel::{Command, World};
use poie_evolution::spec::*;
use poie_iccr::capacity_exact::CapacityProblem;
use poie_iccr::expansion_integration::model_from_graph;
use poie_iccr::model::{EquipmentInstance, EquipmentType, Hypergraph, Quantity, Recipe};
use poie_iccr::seed_search::{minimum_equipment_seed, small_instance_corpus, SeedStatus};
use poie_viability::engine::*;
use std::collections::{BTreeMap, BTreeSet};

fn seed_kinds(problem: &CapacityProblem, added: &[String]) -> Vec<String> {
    let owned = problem.initial_equipment.iter().filter(|(_, n)| **n > 0).map(|(k, _)| k.clone());
    owned.chain(added.iter().cloned()).collect::<BTreeSet<_>>().into_iter().collect()
}

fn successor(problem: &CapacityProblem, kinds: &[String], steps: &[String]) -> BTreeMap<String, i64> {
    let names = problem
        .initial_inventory
        .keys()
        .chain(problem.recipes.iter().flat_map(|r| r.inputs.keys().chain(r.outputs.keys())));
    let recipe = |r: &poie_iccr::capacity_exact::CapacityRecipe| RecipeSpec {
        effect: Effect::Transform,
        inputs: r.inputs.iter().map(|(k, n)| (k.clone(), *n as i64)).collect(),
        min_grade: 0,
        extracts: Amounts::new(),
        outputs: r.outputs.iter().map(|(k, n)| (k.clone(), *n as i64)).collect(),
        exports: false,
        waste_g: 0,
        uses: r
            .equipment_requirement
            .keys()
            .map(|k| Use { capability: k.clone(), min_precision: 0, wear: 0, sets_grade: false })
            .collect(),
        energy: r.energy_j.ceil() as i64,
        releases: 0,
        duration: (r.duration_s.ceil() as i64).max(1),
        yield_ppm: PPM,
        grade_delta: 0,
        max_grade: 1000,
        occupies: Amounts::new(),
    };
    let kind = |k: &String| KindSpec {
        mass_g: 0,
        space: 0,
        slots: 1,
        life: 1,
        fatigue: 0,
        ageing: 0,
        capabilities: [k.clone()].into(),
        generates: 0,
        stores: 0,
        haul_g: 0,
        axes: BTreeMap::new(),
        provides: Amounts::new(),
    };
    let recipes: BTreeMap<String, RecipeSpec> = problem.recipes.iter().map(|r| (r.id.clone(), recipe(r))).collect();
    let site = SiteSpec {
        space: 0,
        energy: 1 << 40,
        energy_store: 1 << 40,
        energy_inflow: 0,
        reserves: BTreeMap::new(),
        inventory: problem.initial_inventory.iter().map(|(k, n)| (k.clone(), *n as i64)).collect(),
        inventory_grade: 1000,
        assets: kinds.iter().map(|k| SeedAsset { kind: k.clone(), precision: 1000 }).collect(),
        authorized: recipes.keys().cloned().collect(),
        infrastructure: Amounts::new(),
        budgets: BTreeMap::new(),
    };
    let spec = WorldSpec {
        schema: SCHEMA.into(),
        name: "legacy-fragment".into(),
        epoch: 1 << 40,
        resources: names.map(|n| (n.clone(), ResourceSpec { unit: "u".into(), mass_g: 0, energy: 0 })).collect(),
        kinds: kinds.iter().map(|k| (k.clone(), kind(k))).collect(),
        recipes,
        sites: [("s".to_string(), site)].into(),
        links: vec![],
        hidden: Hidden::default(),
    };
    let mut world = World::new(spec).expect("fragment world");
    for step in steps {
        let tools = problem.recipes.iter().find(|r| r.id == *step).expect("step").equipment_requirement.keys();
        let tools = tools.map(|k| *world.state.assets.iter().find(|(_, a)| a.kind == *k).expect("tool").0).collect();
        let command = Command::Start { site: "s".into(), recipe: step.clone(), tools, target: None, design: None };
        world.apply(command).unwrap_or_else(|e| panic!("{step}: {e}"));
        let to = world.state.jobs.values().next().expect("running").end;
        world.apply(Command::Advance { to }).expect("time advances");
    }
    world.spec.resources.keys().map(|r| (r.clone(), world.state.stock("s", r, 0))).filter(|(_, n)| *n > 0).collect()
}

fn legacy(problem: &CapacityProblem, kinds: &[String], steps: &[String]) -> BTreeMap<String, i64> {
    let quantity = |m: &BTreeMap<String, u32>| -> Vec<Quantity> {
        m.iter().map(|(r, n)| Quantity { resource: r.clone(), amount: *n as f64 }).collect()
    };
    let used: BTreeSet<&String> = steps.iter().collect();
    let recipes: Vec<Recipe> = problem
        .recipes
        .iter()
        .filter(|r| used.contains(&r.id))
        .map(|r| Recipe {
            id: r.id.clone(),
            inputs: quantity(&r.inputs),
            outputs: quantity(&r.outputs),
            outputs_equipment: vec![],
            requires_capabilities: r.equipment_requirement.keys().map(|k| format!("cap-{k}")).collect(),
            requires_equipment: vec![],
            duration_s: r.duration_s,
            energy_j: r.energy_j,
            waste: vec![],
            verified: true,
        })
        .collect();
    let equipment_type = |k: &String| EquipmentType {
        id: k.clone(),
        capabilities: [format!("cap-{k}")].into(),
        initial_health: 1.0,
        min_health: 0.0,
        wear_per_use: 0.0,
    };
    let instance =
        |k: &String| EquipmentInstance { id: format!("{k}-1"), kind: k.clone(), health: 1.0, verified: true };
    let names = problem.initial_inventory.keys().cloned();
    let graph = Hypergraph {
        resources: names
            .chain(recipes.iter().flat_map(|r| r.inputs.iter().chain(&r.outputs).map(|q| q.resource.clone())))
            .collect(),
        equipment_types: kinds.iter().map(|k| (k.clone(), equipment_type(k))).collect(),
        equipment: kinds.iter().map(instance).collect(),
        recipes,
        initial_inventory: problem.initial_inventory.iter().map(|(r, n)| (r.clone(), *n as f64)).collect(),
    };
    let model = model_from_graph(&graph).expect("legacy model");
    let duration = |s: &String| problem.recipes.iter().find(|r| r.id == *s).expect("step").duration_s;
    let task = |(i, s): (usize, &String)| ExplicitRepairTask {
        task_id: format!("s{i}"),
        process: s.clone(),
        duration_s: duration(s),
        robot_alternatives: vec!["robot-m1".into()],
        requires: i.checked_sub(1).map(|p| format!("s{p}")).into_iter().collect(),
        steps: vec![],
    };
    let group = ExplicitRepairGroup {
        group_id: "conformance".into(),
        restoration_target: "robot-m1".into(),
        tasks: steps.iter().enumerate().map(task).collect(),
        lifecycle: RepairLifecycleMode::TaskRelease,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: steps.iter().map(duration).sum::<f64>() + 60.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let outcome = run_engine_with_repair_group(&model, &options, &group).expect("legacy run");
    let known: BTreeSet<&String> = graph.resources.iter().collect();
    outcome
        .final_inventory
        .iter()
        .filter(|(r, n)| known.contains(r) && **n > 1e-9)
        .map(|(r, n)| (r.clone(), n.round() as i64))
        .collect()
}

#[test]
fn successor_kernel_matches_the_legacy_engine_on_every_corpus_witness() {
    let optional: Vec<String> = ["press-a", "press-b", "press-c"].map(String::from).into();
    let mut compared = 0;
    for (case, problem) in small_instance_corpus().iter().enumerate() {
        let found = minimum_equipment_seed(problem, &optional, 100_000).unwrap();
        if found.status != SeedStatus::ProvenMinimal {
            continue;
        }
        let (kinds, steps) = (seed_kinds(problem, &found.added_equipment.unwrap()), found.steps.unwrap());
        assert_eq!(successor(problem, &kinds, &steps), legacy(problem, &kinds, &steps), "case {case}");
        compared += 1;
    }
    assert_eq!(compared, 81);
}
