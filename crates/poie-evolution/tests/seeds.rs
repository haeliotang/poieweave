// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seed search on worlds small enough to check by hand (Gate 2).

use poie_evolution::kernel::{Command, World};
use poie_evolution::seeds::{attempt, problem, Component, Finding, Part, SeedProblem, Verdict};
use poie_evolution::spec::*;

const LIMIT: usize = 200_000;

/// Make one part from metal, with a lathe or a press; nothing is there.
fn bench(edit: impl Fn(&mut SeedProblem)) -> SeedProblem {
    let mut p = problem(1);
    let site = p.spec.sites.get_mut("site").unwrap();
    (site.space, site.energy, site.energy_inflow) = (6, 0, 0);
    (site.inventory, site.reserves, site.budgets) = Default::default();
    site.authorized = ["cut-part".to_string()].into();
    for (name, energy, metal) in [("cut-part", 4, 2), ("form-part", 1, 1)] {
        let r = p.spec.recipes.get_mut(name).unwrap();
        (r.energy, r.duration) = (energy, 2);
        assert_eq!(r.inputs["metal"], metal);
        r.occupies.clear();
        r.uses[0].min_precision = 0;
    }
    p.spec.kinds.get_mut("lathe").unwrap().capabilities = ["cut".to_string()].into();
    let machine = |k: &str| Part::Machine { kind: k.into(), precision: 800 };
    p.offer = vec![
        Component { part: machine("lathe"), most: 2, cost: 5 },
        Component { part: machine("press"), most: 1, cost: 7 },
        Component { part: Part::Stock { resource: "metal".into(), qty: 2 }, most: 1, cost: 1 },
        Component { part: Part::Energy { amount: 4 }, most: 1, cost: 2 },
        Component { part: Part::Knowledge { recipe: "form-part".into() }, most: 1, cost: 3 },
    ];
    (p.stock, p.machines, p.deadline) = ([("part".to_string(), 1)].into(), Amounts::new(), 4);
    edit(&mut p);
    p
}

#[test]
fn the_smallest_seed_depends_on_what_is_counted() {
    let p = bench(|_| {});
    let a = p.answer(LIMIT).unwrap();
    assert_eq!(a.irreducible, [vec![0, 1, 1, 1, 1], vec![1, 0, 1, 1, 0]], "two ways to begin");
    let cost = &a.best["cost"];
    assert_eq!((cost.verdict, cost.value), (Verdict::ProvenMinimal, Some(8)));
    assert_eq!(a.best["dependencies"].value, Some(3));
    assert_eq!(a.best["time"].value, Some(2));
    // Two lathes survive the loss of one; so do a lathe and a press.
    assert_eq!((a.tolerant.verdict, a.tolerant.value), (Verdict::ProvenMinimal, Some(13)));
    let row = a.rows.iter().find(|r| Some(&r.seed) == cost.seed.as_ref()).unwrap();
    let mut world = World::new(p.world(&row.seed)).unwrap();
    row.witness.iter().for_each(|c| drop(world.apply(c.clone()).unwrap()));
    assert!(p.reached(&world));
}

#[test]
fn impossible_too_slow_and_undecided_are_three_things() {
    let hopeless = bench(|p| p.offer.truncate(3)).answer(LIMIT).unwrap();
    assert_eq!(hopeless.best["cost"].verdict, Verdict::ProvenInfeasible, "there is no energy at all");
    let slow = bench(|p| p.deadline = 1).answer(LIMIT).unwrap();
    assert_eq!(slow.best["cost"].verdict, Verdict::InfeasibleWithinBound);
    let cut_short = bench(|_| {}).answer(1).unwrap();
    assert_eq!(cut_short.best["cost"].verdict, Verdict::SearchLimit);
    let undecided = cut_short.rows.iter().filter(|r| r.finding == Finding::StructurallyReachable).count();
    assert!(undecided > 0);
    assert!(cut_short.rows.iter().all(|r| r.finding != Finding::InfeasibleWithinBound));
}

#[test]
fn a_larger_seed_can_be_worse() {
    // Where a press must be built, brought machines can leave no room for it.
    let p = bench(|p| {
        p.machines = [("press".to_string(), 1)].into();
        p.stock.clear();
        let site = p.spec.sites.get_mut("site").unwrap();
        site.space = 2;
        site.inventory = [("metal".to_string(), 9), ("part".to_string(), 9)].into();
        site.authorized = ["build-press".to_string(), "commission-press".to_string()].into();
        for r in ["build-press", "commission-press"] {
            let r = p.spec.recipes.get_mut(r).unwrap();
            (r.energy, r.duration) = (0, 1);
            r.uses.clear();
            r.occupies.clear();
        }
    });
    let find = |seed: [i64; 5]| p.decide(&seed, LIMIT).finding;
    assert_eq!(find([0, 0, 0, 0, 0]), Finding::ExecutablyReachable);
    assert_eq!(find([1, 0, 0, 0, 0]), Finding::ExecutablyReachable);
    assert_eq!(find([2, 0, 0, 0, 0]), Finding::InfeasibleWithinBound);
    assert_eq!(find([2, 1, 0, 0, 0]), Finding::ProvenInfeasible, "it cannot even be delivered");
}

#[test]
fn a_surprise_leads_to_a_new_plan_or_to_no_verdict() {
    let p = bench(|p| p.deadline = 6);
    let what = Disturbance::AssetDestruction { kind: "lathe".into(), count: 1, max_generation: None };
    let surprise = Scheduled { tick: 1, site: "site".into(), what };
    let one = attempt(&p, &[1, 0, 1, 1, 0], false, surprise.clone(), LIMIT).unwrap();
    assert_eq!(one.finding, Some(Verdict::Unresolved), "the seed does work without the accident");
    // The accident cost the metal; more of it was brought.
    let rich = bench(|p| {
        p.deadline = 6;
        p.offer[2].part = Part::Stock { resource: "metal".into(), qty: 4 };
        p.offer[3].part = Part::Energy { amount: 8 };
    });
    let two = attempt(&rich, &[2, 0, 1, 1, 0], true, surprise, LIMIT).unwrap();
    assert_eq!((two.finding, two.replans), (Some(Verdict::Feasible), 1));
    assert!(two.commands.iter().any(|c| matches!(c, Command::Start { .. })));
}

#[test]
fn worlds_the_search_cannot_enumerate_exactly_are_refused() {
    let edits: [fn(&mut SeedProblem); 3] = [
        |p| p.spec.kinds.get_mut("lathe").unwrap().slots = 2,
        |p| p.spec.recipes.get_mut("cut-part").unwrap().yield_ppm = 900_000,
        |p| p.spec.sites.get_mut("site").unwrap().inventory_grade = 700,
    ];
    for edit in edits {
        assert!(bench(edit).answer(LIMIT).is_err());
    }
}
