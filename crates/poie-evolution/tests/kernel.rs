// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 1 contract: fail-closed kernel, invariants, durability, no foresight.

use poie_evolution::experiments::{background, execute};
use poie_evolution::invariants::{audit, corrupt, ALL};
use poie_evolution::kernel::{AssetStatus, Command, Entry, Event, World};
use poie_evolution::planner::{act, still_possible};
use poie_evolution::spec::{Disturbance, Scheduled, WorldSpec};
use poie_evolution::store::{replay, Checkpoint, Delivery, DurableWorld};
use poie_evolution::worlds::{machine_shop, shop_policy, strategy, Shop};
use std::io::Write;

fn shop() -> WorldSpec {
    machine_shop(Shop::default())
}

fn start(recipe: &str, tools: &[u64], target: Option<u64>) -> Command {
    Command::Start { site: "shop".into(), recipe: recipe.into(), tools: tools.to_vec(), target, design: None }
}

fn asset(world: &World, kind: &str) -> u64 {
    *world.state.assets.iter().find(|(_, a)| a.kind == kind).expect("asset of kind").0
}

/// A world with running jobs, stock and history.
fn busy() -> (World, Vec<Entry>) {
    let mut spec = shop();
    spec.hidden.disturbances = background(7, 2_000);
    let run = execute(spec, &shop_policy(), 30);
    let (mut world, mut entries) = (run.world, run.entries);
    act(&mut world, &shop_policy(), &mut entries);
    assert!(!world.state.jobs.is_empty(), "fixture needs work in progress");
    (world, entries)
}

fn scratch(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("poie-evolution-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn a_recipe_that_creates_matter_is_not_a_world() {
    let mut spec = shop();
    *spec.recipes.get_mut("smelt").unwrap().outputs.get_mut("steel").unwrap() += 1;
    let error = World::new(spec).unwrap_err();
    assert!(error.contains("mass imbalance"), "{error}");
}

#[test]
fn refused_commands_leave_no_trace() {
    let (mut world, _) = busy();
    let (digest, chain) = (world.state.digest(), world.chain.clone());
    let lathe = asset(&world, "lathe");
    let gauge = asset(&world, "gauge");
    for command in [
        start("smelt", &[lathe], None),
        start("smelt", &[], None),
        start("turn-module", &[lathe, lathe], None),
        start("commission-lathe", &[gauge], Some(lathe)),
        start("no-such-recipe", &[], None),
        start("mine", &[9_999_999], None),
        Command::Advance { to: world.state.tick },
        Command::Ship { legs: vec![] },
    ] {
        assert!(world.apply(command.clone()).is_err(), "{command:?} must be refused");
        assert_eq!((world.state.digest(), &world.chain), (digest.clone(), &chain), "{command:?}");
    }
}

#[test]
fn authorization_is_enforced_by_the_kernel_not_the_planner() {
    let mut spec = shop();
    spec.sites.get_mut("shop").unwrap().authorized.remove("mine");
    let mut world = World::new(spec).unwrap();
    let miner = asset(&world, "miner");
    assert!(world.apply(start("mine", &[miner], None)).unwrap_err().contains("not authorized"));
}

#[test]
fn a_new_machine_works_only_after_commissioning_and_wears_out() {
    let mut world = World::new(shop()).unwrap();
    let (lathe, assembler, gauge) = (asset(&world, "lathe"), asset(&world, "assembler"), asset(&world, "gauge"));
    world.apply(start("build-gauge", &[lathe, assembler], None)).unwrap();
    let done = world.apply(Command::Advance { to: 8 }).unwrap();
    let new = done.events.iter().find_map(|e| match e {
        Event::AssetCreated { asset, generation: 1, .. } => Some(*asset),
        _ => None,
    });
    let new = new.expect("a first-generation gauge");
    assert_eq!(world.state.assets[&new].makers, vec![lathe, assembler]);
    let commission = |tool| start("commission-gauge", &[tool], Some(new));
    assert!(world.apply(commission(new)).is_err(), "it cannot vouch for itself");
    world.apply(commission(gauge)).unwrap();
    world.apply(Command::Advance { to: 10 }).unwrap();
    assert_eq!(world.state.assets[&new].status, AssetStatus::Available);
    // Idle ageing alone eventually disables it.
    world.apply(Command::Advance { to: 6_100 }).unwrap();
    assert_eq!(world.state.assets[&new].status, AssetStatus::Failed);
    assert!(audit(&world).is_empty());
}

#[test]
fn losing_a_tool_in_flight_aborts_the_job_and_keeps_the_matter() {
    let mut spec = shop();
    let what = Disturbance::AssetFailure { kind: "lathe".into(), count: 2 };
    spec.hidden.disturbances = vec![Scheduled { tick: 3, site: "shop".into(), what }];
    let mut world = World::new(spec).unwrap();
    let (lathe, assembler) = (asset(&world, "lathe"), asset(&world, "assembler"));
    world.apply(start("build-gauge", &[lathe, assembler], None)).unwrap();
    let events = world.apply(Command::Advance { to: 20 }).unwrap().events;
    assert!(events.iter().any(|e| matches!(e, Event::JobAborted { recipe, tick: 3, .. } if recipe == "build-gauge")));
    assert!(!events.iter().any(|e| matches!(e, Event::AssetCreated { .. })));
    assert_eq!(world.state.sites["shop"].waste_g, 6_000, "consumed inputs become waste, not nothing");
    assert!(audit(&world).is_empty());
}

#[test]
fn every_mandatory_invariant_detects_its_violation() {
    let (clean, _) = busy();
    assert!(audit(&clean).is_empty());
    for invariant in ALL {
        let mut world = clean.clone();
        assert!(corrupt(&mut world.state, invariant), "{invariant:?} is not exercised by the fixture");
        let found = audit(&world);
        assert!(found.iter().any(|v| v.invariant == invariant), "{invariant:?} missed: {found:?}");
        assert!(Checkpoint::of(&world).resume((*world.spec).clone()).is_err(), "{invariant:?} must block resume");
    }
}

#[test]
fn checkpoint_resume_equals_uninterrupted_execution() {
    let (mut world, mut entries) = busy();
    let text = serde_json::to_string(&Checkpoint::of(&world)).unwrap();
    let mut resumed = serde_json::from_str::<Checkpoint>(&text).unwrap().resume((*world.spec).clone()).unwrap();
    let mut again = entries.clone();
    for (w, log) in [(&mut world, &mut entries), (&mut resumed, &mut again)] {
        for _ in 0..400 {
            act(w, &shop_policy(), log);
            let to = w.state.tick + 7;
            log.push(w.apply(Command::Advance { to }).unwrap());
        }
    }
    let created =
        |log: &[Entry]| log.iter().flat_map(|e| &e.events).filter(|e| matches!(e, Event::AssetCreated { .. })).count();
    assert!(created(&entries) > 0, "the comparison must cover asset creation");
    assert_eq!(entries, again);
    assert_eq!(world.state, resumed.state);

    let mut forged = serde_json::from_str::<Checkpoint>(&text).unwrap();
    forged.state.sites.get_mut("shop").unwrap().energy += 1;
    assert!(forged.resume((*world.spec).clone()).unwrap_err().contains("altered"));
    let other = machine_shop(Shop { ore: 1, ..Shop::default() });
    assert!(serde_json::from_str::<Checkpoint>(&text).unwrap().resume(other).is_err());
}

#[test]
fn recovery_from_any_crash_point_never_repeats_or_loses_a_command() {
    let mut spec = shop();
    spec.hidden.disturbances = background(3, 1_500);
    let run = execute(spec.clone(), &shop_policy(), 24);
    let lines: Vec<String> = run.entries.iter().map(|e| serde_json::to_string(e).unwrap() + "\n").collect();
    let whole = lines.concat();
    assert!(lines.len() >= 120, "only {} crash points", lines.len());
    let path = scratch("crash");
    for crash in 0..120 {
        // Lose power partway through writing entry `crash`.
        let before: usize = lines[..crash].iter().map(String::len).sum();
        let torn = before + (crash * 37) % lines[crash].len();
        std::fs::write(&path, &whole.as_bytes()[..torn]).unwrap();
        let mut w = DurableWorld::open(&path, spec.clone()).unwrap();
        assert_eq!(w.world.seq as usize, crash);
        // The sender cannot know what survived, so it resends from earlier.
        for e in &run.entries[crash.saturating_sub(2)..(crash + 3).min(run.entries.len())] {
            let got = w.submit(e.seq, e.command.clone()).unwrap();
            assert_eq!(got == Delivery::Duplicate, e.seq as usize <= crash);
        }
        let expected = replay(spec.clone(), &run.entries[..(crash + 3).min(run.entries.len())]).unwrap();
        assert_eq!(w.world.state, expected.state, "crash point {crash}");
    }
    // Damage that is not a torn tail is refused, not repaired.
    let mut damaged = whole.clone().into_bytes();
    let digit = whole.find("\"energy\":").unwrap() + 9;
    damaged[digit] = if damaged[digit] == b'1' { b'2' } else { b'1' };
    std::fs::File::create(&path).unwrap().write_all(&damaged).unwrap();
    assert!(DurableWorld::open(&path, spec).is_err());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn plans_do_not_depend_on_the_future() {
    let calm = shop();
    let mut doomed = shop();
    let what = Disturbance::AssetDestruction { kind: "lathe".into(), count: 9, max_generation: None };
    doomed.hidden.disturbances = vec![Scheduled { tick: 1_000, site: "shop".into(), what }];
    let commands = |spec| -> Vec<Command> {
        let run = execute(spec, &strategy("kit"), 40);
        run.entries.into_iter().map(|e| e.command).collect()
    };
    let (a, b) = (commands(calm), commands(doomed));
    let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let reached = a[..shared].iter().filter_map(|c| match c {
        Command::Advance { to } => Some(*to),
        _ => None,
    });
    assert!(reached.max().unwrap() >= 1_000, "decisions diverged before the disturbance");
    assert!(shared < a.len(), "the disturbance must matter afterwards");
}

#[test]
fn a_world_declared_irrecoverable_never_serves_again() {
    let mut spec = shop();
    let what = Disturbance::AssetFailure { kind: "assembler".into(), count: 9 };
    spec.hidden.disturbances = vec![Scheduled { tick: 1_000, site: "shop".into(), what }];
    let mut run = execute(spec, &shop_policy(), 60);
    assert!(run.report.irrecoverable_at.is_some());
    let delivered = run.world.state.sites["shop"].exported.clone();
    for _ in 0..300 {
        act(&mut run.world, &shop_policy(), &mut run.entries);
        let to = run.world.state.tick + 10;
        run.world.apply(Command::Advance { to }).unwrap();
    }
    assert_eq!(run.world.state.sites["shop"].exported, delivered);
    assert!(!still_possible(&run.world, "shop").contains("serve"));
}

/// Seed 900104 once let an asset be scrapped while another job was using it.
#[test]
fn random_networks_respect_every_invariant() {
    for seed in [900_104].into_iter().chain(800_001..800_041) {
        let case = poie_evolution::fuzz::case(seed, 80);
        let accepted: Vec<Entry> = case.attempts.into_iter().filter_map(|a| a.entry).collect();
        assert_eq!(replay(case.spec, &accepted).unwrap().state, case.checkpoint.state, "seed {seed}");
    }
}
