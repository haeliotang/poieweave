// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sustained operation is proven by a schedule that closes, refuted by a
//! finite graph without an exporting cycle, and never read off a long run.

use poie_evolution::kernel::World;
use poie_evolution::rate::{audit, audit_rough, check, Bound};
use poie_evolution::renewal::{search, Round};
use poie_evolution::sustain::{
    analyse, bench, check_lasso, endure, plain, play, replay, scaled, shape, twin, Bench, Lasso, Move,
};

const K: i64 = 12;

fn small() -> Bench {
    Bench { life: 11, ..Bench::default() }
}

#[test]
fn a_lap_returns_to_its_shape_although_clock_and_identities_move_on() {
    let spec = bench(small());
    let found = analyse(&spec, K, 100_000).unwrap();
    assert_eq!((found.verdict.as_str(), found.plain), ("SUSTAINABLE", true));
    let lasso = found.lasso.unwrap();
    assert_eq!(lasso.kind, "exact");
    let mut world = World::new(spec.clone()).unwrap();
    for step in &lasso.prefix {
        play(&mut world, step).unwrap();
    }
    let (before, tick, ids) = (shape(&world), world.state.tick, world.state.next_id);
    let units: i64 = lasso.cycle.iter().map(|step| play(&mut world, step).unwrap()).sum();
    assert!(units > 0 && world.state.tick > tick && world.state.next_id > ids);
    assert_eq!(shape(&world), before);
    // Every machine of the first lap is gone: the fleet was renewed, not kept.
    assert!(world.state.assets.keys().all(|id| *id > ids));
    assert_eq!(check_lasso(&spec, &lasso, 20).unwrap().laps_replayed, 20);
}

#[test]
fn a_lasso_that_does_not_close_is_refused() {
    let spec = bench(small());
    let lasso = analyse(&spec, K, 100_000).unwrap().lasso.unwrap();
    let mut short = lasso.clone();
    short.cycle.pop();
    assert!(check_lasso(&spec, &short, 3).is_err());
    let idle = Lasso { kind: "exact".into(), prefix: vec![], cycle: vec![] };
    assert!(check_lasso(&spec, &idle, 3).unwrap_err().contains("exports nothing"));
    let ghost = Lasso {
        cycle: vec![Move::Start { site: "bench".into(), recipe: "serve".into(), tools: vec![7], target: None }],
        ..idle
    };
    assert!(check_lasso(&spec, &ghost, 3).is_err());
}

#[test]
fn a_short_lived_machine_is_refuted_with_the_most_it_can_ever_serve() {
    // The reserve seeps back and every recipe has its inputs: nothing
    // qualitative is missing. The machine just dies before its successor works.
    let found = analyse(&bench(Bench { life: 7, ..Bench::default() }), K, 100_000).unwrap();
    assert_eq!(found.verdict, "UNSUSTAINABLE");
    assert_eq!((found.most_units, found.attained, found.saturated), (Some(2), true, 0));
    assert!(found.lasso.is_none());
}

#[test]
fn slag_that_nothing_uses_grows_for_ever_and_the_lasso_says_so() {
    let spec = bench(Bench { slag: true, ..small() });
    let found = analyse(&spec, K, 400_000).unwrap();
    assert_eq!(found.verdict, "SUSTAINABLE");
    let (lasso, proof) = (found.lasso.unwrap(), found.proof.unwrap());
    assert_eq!(lasso.kind, "dominating");
    assert!(proof.growth["bench/slag"] >= 1 && proof.growth.len() == 1);
    // The same schedule is not an exact lasso: the shape never comes back.
    assert!(check_lasso(&spec, &Lasso { kind: "exact".into(), ..lasso }, 3).is_err());
}

#[test]
fn more_stock_is_no_proof_where_grades_differ() {
    let twin = bench(Bench { stock: 6, ..Bench::default() });
    let graded = bench(Bench { stock: 6, graded: true, ..Bench::default() });
    assert!(plain(&twin).is_ok() && plain(&graded).is_err());
    let lasso = Lasso { kind: "dominating".into(), ..analyse(&twin, K, 400_000).unwrap().lasso.unwrap() };
    assert!(check_lasso(&twin, &lasso, 5).is_ok());
    assert!(check_lasso(&graded, &lasso, 5).unwrap_err().contains("proves nothing here"));
    // Replayed regardless, the first lap looks closed and a later one fails.
    assert!(replay(&graded, &lasso, 1, false).is_ok());
    assert!(replay(&graded, &lasso, 40, false).unwrap_err().contains("refused"));
}

#[test]
fn ten_thousand_ticks_of_service_do_not_make_a_world_sustainable() {
    let lasso = analyse(&bench(Bench::default()), K, 100_000).unwrap().lasso.unwrap();
    let deep = bench(Bench { regen: 0, reserve: 4_000, ..Bench::default() });
    let (laps, units, ticks, refusal) = endure(&deep, &lasso, 100_000).unwrap();
    assert!(ticks > 10_000 && units >= 2_000 && laps < 100_000);
    assert!(refusal.unwrap().contains("exhausted"));
}

fn plant_round(period: i64) -> Round {
    let fleet = [("welder", 2), ("boiler", 3), ("rig", 1), ("still", 1), ("furnace", 1), ("mill", 1)];
    Round {
        site: "plant".into(),
        service: "serve".into(),
        serves: 1,
        fleet: fleet.map(|(k, n)| (k.to_string(), n)).into(),
        period,
        energy_floor: 4000,
        mend_pct: 20,
    }
}

#[test]
fn an_exact_lasso_must_return_every_lot() {
    // Round 54's checker compared only totals here: the cycle ends with as
    // much ore as it began with, but poorer.
    let twin = bench(Bench { stock: 6, ..Bench::default() });
    let lasso = analyse(&twin, K, 300_000).unwrap().lasso.unwrap();
    let graded = bench(Bench { graded: true, stock: 6, ..Bench::default() });
    let exact = Lasso { kind: "exact".into(), ..lasso };
    assert!(check_lasso(&twin, &exact, 3).is_ok());
    assert!(check_lasso(&graded, &exact, 1).unwrap_err().contains("does not return to its shape"));
}

#[test]
fn a_fleet_of_many_kinds_is_renewed_for_ever() {
    let spec = scaled("plant", 60, 100, 100).unwrap();
    assert!(plain(&spec).is_err());
    let lasso = search(&spec, &plant_round(1000), 40, false).unwrap().lasso.unwrap();
    assert!(check_lasso(&spec, &lasso, 3).unwrap().units_per_lap > 0);
    assert_eq!(twin(&spec, &lasso, 1500, 1, false).unwrap(), (1500, None));
    assert!(twin(&spec, &lasso, 1500, 1, true).unwrap().1.is_some());
    assert!(audit(&spec, &lasso, 1500).unwrap().broken.is_empty());
}

#[test]
fn a_worn_machine_may_use_more_than_it_has_left() {
    // The rows allow for it; rows that forget it are broken by real runs.
    for seed in 0..40 {
        assert!(audit_rough(seed, 400, true).unwrap().broken.is_empty(), "seed {seed}");
    }
    assert!((0..40).any(|seed| audit_rough(seed, 400, false).unwrap().broken.contains_key("health/rig")));
}

#[test]
fn a_bound_needs_multipliers_that_prove_it() {
    // One rig on one unit of power: a piece takes 1 unit to dig half of and
    // 1 to serve, so energy alone allows 2/3 of a piece per tick. Scrapping
    // yields ore too, but no more machines than were built.
    let spec = bench(Bench::default());
    let of = |items: &[(&str, &str)]| items.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let proven = Bound {
        schema: "poie.iccr3-rate-bound/2".into(),
        bound: Some("2/3".into()),
        once: Some("2".into()),
        dual: of(&[("energy", "2/3"), ("scrapped/rig", "2/3"), ("stock/ore", "1/3"), ("sun", "2/3")]),
        rates: of(&[]),
    };
    let checked = check(&spec, &proven).unwrap();
    assert!(checked.positive && !checked.attained);
    let lower = Bound { bound: Some("1/2".into()), ..proven.clone() };
    assert!(check(&spec, &lower).unwrap_err().contains("another bound"));
    let short = Bound { dual: of(&[("energy", "2/3"), ("sun", "2/3")]), ..proven.clone() };
    assert!(check(&spec, &short).unwrap_err().contains("do not cover"));
    let negative = Bound { dual: of(&[("energy", "-2/3")]), ..proven };
    assert!(check(&spec, &negative).unwrap_err().contains("negative"));
}
