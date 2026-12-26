// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Infrastructure, budgets and waiting orders (Gate 1, dimensions 6, 8, 12).

use poie_evolution::fuzz::{generate, Mode};
use poie_evolution::invariants::{audit, Invariant};
use poie_evolution::kernel::{Command, Event, World};
use poie_evolution::spec::*;
use poie_evolution::store::Checkpoint;
use poie_evolution::worlds::{machine_shop, Shop};

/// Two gauges that need no input, a slow job and a quick one.
fn yard(edit: impl Fn(&mut WorldSpec)) -> World {
    let mut spec = machine_shop(Shop::default());
    let mut slow = spec.recipes["mine"].clone();
    (slow.uses, slow.energy, slow.duration) = (vec![], 10, 10);
    slow.occupies = [("grid".to_string(), 1)].into();
    spec.recipes.insert("slow".into(), slow.clone());
    let gauge = Use { capability: "probe".into(), min_precision: 0, wear: 1, sets_grade: false };
    let quick = RecipeSpec { uses: vec![gauge], duration: 2, occupies: Amounts::new(), ..slow };
    spec.recipes.insert("quick".into(), quick);
    spec.kinds.get_mut("gauge").unwrap().capabilities.insert("probe".into());
    let site = spec.sites.get_mut("shop").unwrap();
    site.authorized.extend(["slow".to_string(), "quick".to_string()]);
    site.infrastructure = [("grid".to_string(), 2)].into();
    edit(&mut spec);
    World::new(spec).unwrap()
}

fn start(recipe: &str, tools: &[u64]) -> Command {
    Command::Start { site: "shop".into(), recipe: recipe.into(), tools: tools.to_vec(), target: None, design: None }
}

fn order(recipe: &str, tools: &[u64]) -> Command {
    Command::Order { site: "shop".into(), recipe: recipe.into(), tools: tools.to_vec(), target: None, design: None }
}

fn gauge(world: &World) -> u64 {
    *world.state.assets.iter().find(|(_, a)| a.kind == "gauge").unwrap().0
}

fn started(events: &[Event]) -> Vec<u64> {
    let order = |e: &Event| if let Event::OrderStarted { order, .. } = e { Some(*order) } else { None };
    events.iter().filter_map(order).collect()
}

#[test]
fn infrastructure_admits_only_what_fits() {
    let mut world = yard(|_| {});
    world.apply(start("slow", &[])).unwrap();
    world.apply(start("slow", &[])).unwrap();
    assert!(world.apply(start("slow", &[])).unwrap_err().contains("no free grid"));
    world.apply(Command::Advance { to: 10 }).unwrap();
    world.apply(start("slow", &[])).unwrap();
}

#[test]
fn losing_infrastructure_aborts_the_newest_jobs_and_keeps_their_matter() {
    let mut world = yard(|spec| {
        spec.sites.get_mut("shop").unwrap().infrastructure = [("grid".to_string(), 1)].into();
        spec.kinds.get_mut("gauge").unwrap().provides = [("grid".to_string(), 1)].into();
        let what = Disturbance::AssetFailure { kind: "gauge".into(), count: 99 };
        spec.hidden.disturbances = vec![Scheduled { tick: 5, site: "shop".into(), what }];
    });
    let mut jobs = vec![];
    while let Ok(e) = world.apply(start("slow", &[])) {
        let Event::JobStarted { job, .. } = e.events[0] else { panic!() };
        jobs.push(job);
    }
    assert!(jobs.len() > 1, "machines must add to the site's own line");
    let events = world.apply(Command::Advance { to: 6 }).unwrap().events;
    let aborted: Vec<u64> =
        events.iter().filter_map(|e| if let Event::JobAborted { job, .. } = e { Some(*job) } else { None }).collect();
    assert_eq!(aborted, jobs[1..].iter().rev().copied().collect::<Vec<_>>(), "newest first, the oldest survives");
    assert!(world.state.sites["shop"].waste_g > 0);
    assert!(audit(&world).is_empty());
}

#[test]
fn budgets_bind_exactly_and_return_with_their_period() {
    for (meter, limit) in [("energy", 20), ("start/quick", 2)] {
        let mut world = yard(|spec| {
            let budgets = &mut spec.sites.get_mut("shop").unwrap().budgets;
            budgets.insert(meter.into(), BudgetSpec { limit, period: 100 });
        });
        let tool = gauge(&world);
        for _ in 0..2 {
            world.apply(start("quick", &[tool])).unwrap();
            world.apply(Command::Advance { to: world.state.tick + 2 }).unwrap();
        }
        let before = world.state.digest();
        assert!(world.apply(start("quick", &[tool])).unwrap_err().contains("budget"), "{meter}");
        assert_eq!(world.state.digest(), before);
        world.apply(Command::Advance { to: 99 }).unwrap();
        assert!(world.apply(start("quick", &[tool])).is_err());
        world.apply(Command::Advance { to: 100 }).unwrap();
        world.apply(start("quick", &[tool])).unwrap();
    }
}

#[test]
fn orders_are_served_first_come_first_served_per_machine() {
    let mut world = yard(|_| {});
    let tool = gauge(&world);
    world.apply(start("slow", &[])).unwrap();
    world.apply(start("slow", &[])).unwrap();
    // The first order lacks a line, the second a machine, the third nothing.
    let blocked = world.apply(order("slow", &[])).unwrap();
    assert!(started(&blocked.events).is_empty());
    let first = world.apply(order("quick", &[tool])).unwrap();
    assert_eq!(started(&first.events).len(), 1, "it shares nothing with the order before it");
    let ids: Vec<u64> = (0..3)
        .map(|_| match world.apply(order("quick", &[tool])).unwrap().events[..] {
            [Event::OrderPlaced { order }] => order,
            ref other => panic!("{other:?}"),
        })
        .collect();
    world.apply(Command::Cancel { order: ids[1] }).unwrap();
    assert!(world.apply(Command::Cancel { order: ids[1] }).is_err());
    let events = world.apply(Command::Advance { to: 6 }).unwrap().events;
    assert_eq!(started(&events), [ids[0], ids[2]]);
    assert!(world.apply(order("forbidden", &[])).is_err());
    assert!(world.apply(order("quick", &[])).is_err(), "an order that could never start is refused");
}

/// Waiting orders must not make the outcome depend on how often one looks.
#[test]
fn advancing_in_one_step_or_tick_by_tick_is_the_same() {
    let mut served = 0;
    for seed in 981_001..981_061 {
        let case = generate(seed, 100, Mode::Limited);
        let (mut whole, mut ticks) = (World::new(case.spec.clone()).unwrap(), World::new(case.spec).unwrap());
        for a in case.attempts {
            let Some(entry) = a.entry else { continue };
            served += started(&entry.events).len();
            whole.apply(a.command.clone()).unwrap();
            match a.command {
                Command::Advance { to } => {
                    while ticks.state.tick < to {
                        ticks.apply(Command::Advance { to: ticks.state.tick + 1 }).unwrap();
                    }
                }
                other => drop(ticks.apply(other).unwrap()),
            }
        }
        assert_eq!(whole.state, ticks.state, "seed {seed}");
    }
    assert!(served > 100, "only {served} orders were served");
}

#[test]
fn forged_limits_block_resume() {
    let mut world = yard(|spec| {
        spec.sites.get_mut("shop").unwrap().budgets =
            [("energy".to_string(), BudgetSpec { limit: 50, period: 0 })].into();
    });
    let tool = gauge(&world);
    world.apply(start("slow", &[])).unwrap();
    world.apply(start("quick", &[tool])).unwrap();
    world.apply(order("quick", &[tool])).unwrap();
    assert!(audit(&world).is_empty());
    type Forgery = (Invariant, fn(&mut World));
    let forgeries: [Forgery; 5] = [
        (Invariant::AuthorizationPreservation, |w| w.state.sites.get_mut("shop").unwrap().spent.clear()),
        (Invariant::AuthorizationPreservation, |w| {
            w.state.sites.get_mut("shop").unwrap().spent.insert("energy".into(), 51);
        }),
        (Invariant::AuthorizationPreservation, |w| {
            w.state.orders.values_mut().for_each(|o| o.recipe = "forbidden".into());
        }),
        (Invariant::TemporalCausality, |w| w.state.orders.values_mut().for_each(|o| o.placed = 99)),
        (Invariant::CapacityAdmissibility, |w| {
            let slow = w.state.jobs.values().find(|j| j.recipe == "slow").unwrap().clone();
            w.state.jobs.extend((1..=2).map(|i| (w.state.next_id + i, slow.clone())));
            w.state.next_id += 2;
        }),
    ];
    for (i, (invariant, forge)) in forgeries.into_iter().enumerate() {
        let mut forged = world.clone();
        forge(&mut forged);
        assert!(audit(&forged).iter().any(|v| v.invariant == invariant), "forgery {i}");
        assert!(Checkpoint::of(&forged).resume((*forged.spec).clone()).is_err(), "forgery {i}");
    }
}

#[test]
fn impossible_limits_are_not_a_world() {
    let edits: [fn(&mut WorldSpec); 5] = [
        |s| {
            s.recipes.get_mut("mine").unwrap().occupies.insert("grid".into(), -1);
        },
        |s| {
            s.kinds.get_mut("gauge").unwrap().provides.insert("grid".into(), -1);
        },
        |s| {
            s.sites.get_mut("shop").unwrap().infrastructure.insert("grid".into(), -1);
        },
        |s| {
            s.sites.get_mut("shop").unwrap().budgets.insert("money".into(), BudgetSpec { limit: 1, period: 0 });
        },
        |s| {
            s.sites.get_mut("shop").unwrap().budgets.insert("energy".into(), BudgetSpec { limit: 1, period: -1 });
        },
    ];
    for edit in edits {
        let mut spec = machine_shop(Shop::default());
        assert!(spec.validate().is_ok());
        edit(&mut spec);
        assert!(spec.validate().is_err());
    }
}
