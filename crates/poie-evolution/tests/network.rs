// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Networks of many sites: generation, planning, carrying out, going on.

use poie_evolution::campaign::{campaign, Spent};
use poie_evolution::index::Index;
use poie_evolution::invariants::audit;
use poie_evolution::kernel::{Command, World};
use poie_evolution::network::{network, shocks, topology, TOPOLOGIES};
use poie_evolution::scale::{closure, impossible, plan, used, Effort, Net};
use poie_evolution::store::DurableWorld;
use poie_evolution::trial::{trial, Trial, EFFORT};
use poie_evolution::worlds::Rng;
use std::collections::BTreeSet;

#[test]
fn every_topology_is_one_piece_and_a_shape_of_its_own() {
    let mut shapes = BTreeSet::new();
    for kind in TOPOLOGIES {
        for n in [16, 100] {
            let roads = topology(kind, n, &mut Rng(7)).unwrap();
            assert!(roads.iter().all(|(a, b)| a < b && *b < n), "{kind}");
            let mut seen = BTreeSet::from([0]);
            loop {
                let more: Vec<usize> = (roads.iter())
                    .flat_map(|(a, b)| [(*a, *b), (*b, *a)])
                    .filter(|(a, b)| seen.contains(a) && !seen.contains(b))
                    .map(|(_, b)| b)
                    .collect();
                if more.is_empty() {
                    break;
                }
                seen.extend(more);
            }
            assert_eq!(seen.len(), n, "{kind} {n}");
            assert!(shapes.insert((n, roads)), "{kind} repeats another shape");
        }
    }
    assert!(topology("moebius", 16, &mut Rng(1)).is_err());
}

#[test]
fn a_plan_makes_and_brings_what_it_uses() {
    for kind in TOPOLOGIES {
        let net = network(kind, 64, 3).unwrap();
        let world = World::new(net.spec).unwrap();
        let seen = Net::of(&world);
        let p = plan(&seen, &net.demands, &EFFORT);
        let mut stock = seen.stock.clone();
        for ((v, r), n) in &p.plan.batches {
            let r = &seen.recipes[*r];
            stock[seen.at(r.output, *v)] += n * r.pieces;
            r.inputs.iter().for_each(|(x, k)| stock[seen.at(*x, *v)] -= k * n);
        }
        for ((road, good), n) in &p.plan.loads {
            stock[seen.at(*good, seen.roads[*road].from)] -= n;
            stock[seen.at(*good, seen.roads[*road].to)] += n;
        }
        for (i, d) in net.demands.iter().enumerate().filter(|(i, _)| !p.impossible.contains(i)) {
            stock[seen.at(seen.good(&d.resource).unwrap(), d.site)] -= d.pieces;
            assert!(i < net.demands.len());
        }
        assert!(stock.iter().all(|n| *n >= 0), "{kind} uses what nobody makes");
        assert!(used(&seen, &p.plan).iter().zip(&seen.limits).all(|(u, l)| *u == 0 || l.rate > 0));
    }
}

#[test]
fn nobody_is_faster_than_the_bound_and_whoever_can_be_served_is() {
    for (i, kind) in TOPOLOGIES.iter().enumerate() {
        for seed in 1..4 {
            let net = network(kind, 16, seed + 10 * i as u64).unwrap();
            let mut world = World::new(net.spec).unwrap();
            let (c, _) = campaign(&net.demands, &EFFORT, &mut world, &mut Spent::new()).unwrap();
            let served = c.runs.iter().map(|r| r.served).max().unwrap();
            assert!(c.bound.ticks >= c.bound.critical_path && served >= c.bound.ticks, "{kind} {seed}");
            assert_eq!((c.met, c.impossible.len(), c.unresolved.len()), (c.wanted, 0, 0), "{kind} {seed}");
            assert!(audit(&world).is_empty());
        }
    }
}

#[test]
fn a_limit_on_states_makes_plans_coarser_not_wrong() {
    let net = network("grid", 64, 5).unwrap();
    let mut world = World::new(net.spec).unwrap();
    let effort = Effort { limit: 20_000, ..EFFORT };
    let (c, _) = campaign(&net.demands, &effort, &mut world, &mut Spent::new()).unwrap();
    assert!(c.limited > 0);
    assert_eq!(c.met + c.impossible.iter().map(|d| d.pieces).sum::<i64>(), c.wanted);
}

#[test]
fn a_closed_road_is_waited_for_and_a_missing_one_is_not() {
    // The last of 64 sites in a chain can send but not receive.
    let net = network("chain", 64, 1).unwrap();
    let world = World::new(net.spec.clone()).unwrap();
    let seen = Net::of(&world);
    let last = (0..net.demands.len()).filter(|i| net.demands[*i].site == 63).collect::<Vec<_>>();
    assert_eq!(impossible(&seen, &closure(&seen), &net.demands), last);

    let mut spec = network("chain", 16, 2).unwrap().spec;
    spec.hidden.disturbances = shocks(&spec, 2);
    let mut world = World::new(spec).unwrap();
    let demands = network("chain", 16, 2).unwrap().demands;
    let (c, _) = campaign(&demands, &EFFORT, &mut world, &mut Spent::new()).unwrap();
    assert!(c.disturbed > 0 && c.met == c.wanted, "{c:?}");
}

#[test]
fn the_index_follows_the_world() {
    let net = network("random", 64, 9).unwrap();
    let mut spec = net.spec;
    spec.hidden.disturbances = shocks(&spec, 9);
    let mut world = World::new(spec).unwrap();
    campaign(&net.demands, &EFFORT, &mut world, &mut Spent::new()).unwrap();
    let fresh = Index::of(&world.state, &world.spec);
    assert!(fresh.agrees(&world.state.index));
    let mut stale = world.state.clone();
    let busy = *stale.assets.keys().next().unwrap();
    stale.assets.remove(&busy);
    assert!(!Index::of(&stale, &world.spec).agrees(&world.state.index));
}

#[test]
fn a_trial_ends_where_its_journal_says() {
    let dir = std::env::temp_dir().join(format!("poie-trial-{}", std::process::id()));
    let of = Trial { topology: "clusters".into(), nodes: 32, seed: 4, campaigns: 4 };
    let one = trial(&of, &dir).unwrap();
    assert_eq!(one["long"]["replay_agrees"], true);
    assert_eq!(one["long"]["torn"]["agrees"], true);
    assert_eq!(one["long"]["violations"], 0);
    // Nothing in the result depends on the clock.
    assert_eq!(one, trial(&of, &dir).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_journal_that_cannot_be_written_stops_the_world() {
    let path = std::env::temp_dir().join(format!("poie-readonly-{}", std::process::id()));
    std::fs::write(&path, "").unwrap();
    let world = World::new(network("ring", 16, 1).unwrap().spec).unwrap();
    let mut w = DurableWorld::go_on(world, std::fs::File::open(&path).unwrap());
    assert!(w.submit(1, Command::Advance { to: 5 }).is_err());
    assert!(w.submit(2, Command::Advance { to: 6 }).is_err(), "went on without a journal");
    assert!(w.stage(Command::Advance { to: 7 }).is_err());
    std::fs::remove_file(path).unwrap();
}
