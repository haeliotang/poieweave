// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The process plant: a second world that lives on the fuel it makes.

use poie_evolution::experiments::execute;
use poie_evolution::kernel::{AssetStatus, World};
use poie_evolution::planner::{possible_with, still_possible};
use poie_evolution::plant::{plant_policy, plant_strategy, process_plant, shock, Plant};
use poie_evolution::spec::Effect;

#[test]
fn the_plant_receives_no_energy_and_no_recipe_creates_any() {
    let spec = process_plant(Plant::default());
    assert_eq!(spec.sites["plant"].energy_inflow, 0);
    assert!(spec.kinds.values().all(|k| k.generates == 0));
    World::new(spec.clone()).expect("the plant is a valid world");
    // Burning may not release more than the fuel holds: the kernel refuses it.
    let mut free = spec;
    free.recipes.get_mut("burn").unwrap().releases = 101;
    assert!(World::new(free).is_err());
}

#[test]
fn a_calm_plant_serves_every_cycle_on_fuel_it_made_itself() {
    let run = execute(process_plant(Plant::default()), &plant_policy(), 120);
    assert_eq!((run.report.served, run.report.first_failure), (120, None));
    let books = &run.world.state.sites["plant"].energy_ledger;
    assert_eq!(books.generated, 0);
    // More was burnt than the plant started with: the fuel was distilled here.
    assert!(books.released > books.initial, "{books:?}");
}

#[test]
fn a_built_boiler_cannot_test_itself() {
    // Every boiler is destroyed; commissioning a new one needs a boiler.
    let run = execute(shock("asset_destruction", true, 9_101), &plant_strategy("lean"), 150);
    assert!(!run.report.served_at_end);
    assert!(run.report.irrecoverable_at.is_some(), "the loss must be proven, not merely observed");
    let boilers: Vec<_> = run.world.state.assets.values().filter(|a| a.kind == "boiler").collect();
    assert!(!boilers.is_empty() && boilers.iter().all(|a| a.status == AssetStatus::Uncommissioned));
    let possible = possible_with(&run.world, "plant", true);
    assert!(
        possible.contains("build-boiler") && !possible.contains("commission-boiler") && !possible.contains("serve")
    );
    // The older proof is sound but cannot see this: it takes the boiler for usable.
    assert!(still_possible(&run.world, "plant").contains("serve"));
}

#[test]
fn a_dry_field_is_proven_fatal_and_a_fuel_reserve_is_only_a_deeper_buffer() {
    let run = execute(shock("fuel_cut", true, 9_101), &plant_strategy("lean"), 150);
    assert!(run.report.irrecoverable_at.is_some());
    let (lean, reserve) = (plant_strategy("lean"), plant_strategy("fuel-reserve"));
    assert!(reserve.buffers["fuel"] > lean.buffers["fuel"]);
    assert_eq!((reserve.fleet, reserve.protect_kit), (lean.fleet, lean.protect_kit));
    let spec = process_plant(Plant::default());
    assert!(spec.recipes.values().filter(|r| matches!(r.effect, Effect::Transform) && r.releases > 0).count() == 1);
}

#[test]
fn a_still_cannot_be_made_thriftier_and_the_kernel_would_refuse_it() {
    use poie_evolution::plant::evolving_plant;
    let spec = evolving_plant(1, true);
    assert!(spec.kinds.iter().all(|(k, v)| v.axes.contains_key("thrift") != (k == "still")));
    assert_eq!(spec.hidden.truth_pct.len(), 17);
    let mut cheat = spec.clone();
    let axis = cheat.kinds["rig"].axes["thrift"].clone();
    cheat.kinds.get_mut("still").unwrap().axes.insert("thrift".into(), axis);
    // Distilling stores energy in fuel: a thriftier still would create some.
    assert!(World::new(cheat).is_err());
    World::new(spec).expect("the evolving plant is valid");
}

#[test]
fn a_plant_that_holds_back_keeps_fuel_the_service_would_have_sold() {
    use poie_evolution::evolve::live_in;
    use poie_evolution::plant::EVOLVING;
    let policy = (EVOLVING.policy)();
    assert!(policy.hold_back && policy.parallel && policy.batches_per_cycle == 30);
    // Sixty cycles of unlimited demand: the plant sells heat and is still alive.
    let o = live_in(&EVOLVING, "fixed", 970_001, true, 60, None);
    assert!(o.goods > 0 && !o.collapsed && o.designs_tested == 0);
}

#[test]
fn a_federation_of_plants_has_no_sun_and_one_stage_per_specialist() {
    use poie_evolution::plant::{plant_federation, PLANT_STAGES};
    for organisation in ["autarky", "open", "specialist", "isolated", "concentrated"] {
        let (spec, policies) = plant_federation(4, organisation, "uneven", 7);
        assert!(spec.sites.values().all(|s| s.energy_inflow == 0) && spec.kinds.values().all(|k| k.generates == 0));
        assert_eq!(spec.links.is_empty(), matches!(organisation, "autarky" | "isolated"));
        assert_eq!(policies.len(), 4);
        World::new(spec).expect("a valid federation");
    }
    // The same ground under every organisation of a seed.
    let ground = |o: &str| -> Vec<Vec<i64>> {
        let (spec, _) = plant_federation(4, o, "uneven", 7);
        spec.sites.values().map(|s| s.reserves.values().map(|r| r.regen).collect()).collect()
    };
    assert_eq!(ground("open"), ground("specialist"));
    // Specialists: the fuel stage sits on the richest field, metal on the
    // richest deposit of the rest, and each stage is known at one site only.
    let (spec, _) = plant_federation(4, "specialist", "uneven", 7);
    for (stage, recipes) in PLANT_STAGES {
        let mark = recipes.first().copied().unwrap_or("build-rig");
        let knowers: Vec<_> = spec.sites.values().filter(|s| s.authorized.contains(mark)).collect();
        assert_eq!(knowers.len(), 1, "{stage}");
        match stage {
            "fuel" => assert_eq!(knowers[0].reserves["crude"].regen, 12),
            "metal" => assert!(knowers[0].reserves["ore"].regen >= 3),
            _ => {}
        }
    }
}

#[test]
fn two_specialist_plants_trade_fuel_and_plate_and_neither_lives_alone() {
    use poie_evolution::federation::campaign_in;
    use poie_evolution::plant::PLANTS;
    let rows = campaign_in(&PLANTS, &["specialist", "isolated"], 2, "uneven", &["none"], &[970_001], 60, None);
    let (joint, alone) = (&rows[0], &rows[1]);
    assert!(joint.idle_sites == 0 && joint.cells_shipped > 0 && joint.shipments > 0, "{joint:?}");
    assert!(alone.idle_sites == 2 && alone.shipments == 0);
    assert!(joint.goods > 5 * alone.goods);
}
