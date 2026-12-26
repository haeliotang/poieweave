// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Energy carriers, trade between sites and what a member can see.

use poie_evolution::federation::campaign;
use poie_evolution::invariants::{audit, Invariant};
use poie_evolution::kernel::{Command, Consignment, World};
use poie_evolution::planner::View;
use poie_evolution::worlds::federation;

fn start(recipe: &str) -> Command {
    Command::Start { site: "s00".into(), recipe: recipe.into(), tools: vec![], target: None, design: None }
}

fn pair() -> World {
    World::new(federation(2, "specialist", "uneven", 1).0).unwrap()
}

#[test]
fn carriers_move_energy_but_never_create_it() {
    let (spec, _) = federation(2, "specialist", "uneven", 1);
    let mut free = spec.clone();
    free.recipes.get_mut("discharge").unwrap().releases = 2_001;
    assert!(free.validate().unwrap_err().contains("more energy"));
    let mut cheap = spec.clone();
    cheap.recipes.get_mut("charge").unwrap().energy = 1_999;
    assert!(cheap.validate().unwrap_err().contains("more energy"));

    let mut w = World::new(spec).unwrap();
    // Not enough stored energy yet to charge a load.
    assert!(w.apply(start("charge")).is_err());
    w.apply(Command::Advance { to: 40 }).unwrap();
    w.apply(start("charge")).unwrap();
    w.apply(Command::Advance { to: 45 }).unwrap();
    let before = w.state.sites["s00"].energy_ledger.clone();
    w.apply(start("discharge")).unwrap();
    w.apply(Command::Advance { to: 47 }).unwrap();
    let after = &w.state.sites["s00"].energy_ledger;
    assert_eq!((before.released, after.released, after.used), (0, 1_900, before.used));
    assert!(audit(&w).is_empty());

    // Full cells from nowhere balance no site ledger, yet the audit sees them.
    let lots = &mut w.state.sites.get_mut("s00").unwrap().lots;
    let mut cells = lots.remove("cell-empty").unwrap();
    cells.iter_mut().for_each(|l| l.qty *= 100);
    lots.insert("cell-full".into(), cells);
    assert!(audit(&w).iter().any(|v| v.invariant == Invariant::NoUnaccountedExternalInput));
}

#[test]
fn a_trade_happens_on_both_sides_or_not_at_all() {
    let mut w = pair();
    let truck =
        |w: &World, site: &str| *w.state.assets.iter().find(|(_, a)| a.site == site && a.kind == "truck").unwrap().0;
    let leg = |w: &World, from: &str, to: &str, resource: &str, n: i64| Consignment {
        from: from.into(),
        to: to.into(),
        vehicle: truck(w, from),
        resources: [(resource.to_string(), n)].into(),
        assets: vec![],
    };
    let before = w.state.digest();
    let unpaid = vec![leg(&w, "s00", "s01", "steel", 10), leg(&w, "s01", "s00", "part", 1_000)];
    assert!(w.apply(Command::Ship { legs: unpaid }).is_err());
    assert_eq!(w.state.digest(), before);
    let fair = vec![leg(&w, "s00", "s01", "steel", 10), leg(&w, "s01", "s00", "part", 10)];
    w.apply(Command::Ship { legs: fair.clone() }).unwrap();
    // Goods on the road belong to neither stock, and the truck is taken.
    assert_eq!((w.state.stock("s00", "steel", 0), w.state.stock("s01", "steel", 0)), (14, 24));
    assert!(w.apply(Command::Ship { legs: fair }).is_err());
    w.apply(Command::Advance { to: 6 }).unwrap();
    assert_eq!((w.state.stock("s01", "steel", 0), w.state.stock("s00", "part", 0)), (34, 30));
    assert!(audit(&w).is_empty());
}

#[test]
fn a_member_sees_its_own_site_only() {
    let mut w = World::new(federation(4, "open", "uneven", 1).0).unwrap();
    w.apply(Command::Advance { to: 10 }).unwrap();
    let view = View::local(&w, "s01", View::local_spec(&w.spec, "s01").into());
    assert!(view.spec.sites.keys().eq(["s01"]) && view.state.sites.keys().eq(["s01"]));
    assert!(view.state.assets.values().all(|a| a.site == "s01"));
    assert!(view.spec.links.iter().all(|l| l.from == "s01" || l.to == "s01"));
    assert!(view.spec.hidden.disturbances.is_empty());
}

#[test]
fn specialists_live_together_and_die_alone() {
    let runs = campaign(&["specialist", "isolated"], 4, "uneven", &["none"], &[970_003], 40, None);
    assert!(runs[0].idle_sites == 0 && runs[0].machines_shipped > 0 && runs[0].swaps > 0);
    assert!(runs[1].idle_sites == 4 && runs[1].shipments == 0);
    let again = campaign(&["specialist"], 4, "uneven", &["none"], &[970_003], 40, None);
    assert_eq!(again[0].state_sha256, runs[0].state_sha256);
}
