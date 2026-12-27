// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pre-registered experiments (audit/iccr3/round44/PREREG.md). Each run is a
//! complete world whose disturbances are fixed before execution, so every
//! counterfactual is itself replayable from tick 0.

use crate::kernel::{canonical, AssetStatus, Entry, World};
use crate::planner::{possible_with, run, CycleReport, Policy};
use crate::spec::*;
use crate::store::Checkpoint;
use crate::worlds::*;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const FOREVER: i64 = 1 << 40;
const ALL: i64 = 1_000;
/// Generations of +20 precision that lift a seed lathe (850) past 900.
const IMPROVED: i64 = 3;

pub struct Run {
    pub world: World,
    pub entries: Vec<Entry>,
    pub report: CycleReport,
}

pub fn execute(spec: WorldSpec, policy: &Policy, cycles: i64) -> Run {
    execute_watched(spec, policy, cycles, &mut |_| {})
}

fn execute_watched(spec: WorldSpec, policy: &Policy, cycles: i64, watch: &mut dyn FnMut(&World)) -> Run {
    let mut world = World::new(spec).expect("experiment world is valid");
    let mut entries = vec![];
    let report = run(&mut world, policy, cycles, &mut entries, watch);
    let broken = crate::invariants::audit(&world);
    assert!(broken.is_empty(), "invariants violated: {broken:?}");
    Run { world, entries, report }
}

/// Persist everything the independent verifier needs.
pub fn export(world: &World, entries: &[Entry], dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut lines = String::new();
    for e in entries {
        lines.push_str(&serde_json::to_string(e)?);
        lines.push('\n');
    }
    std::fs::write(dir.join("journal.jsonl"), lines)?;
    std::fs::write(dir.join("spec.json"), canonical(&*world.spec))?;
    std::fs::write(dir.join("checkpoint.json"), canonical(&Checkpoint::of(world)))
}

/// Run independent tasks on a bounded number of threads, keeping their order.
pub fn parallel<T: Sync, R: Send>(tasks: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<BTreeMap<usize, R>> = Mutex::new(BTreeMap::new());
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).max(1));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(task) = tasks.get(i) else { break };
                let result = work(task);
                done.lock().expect("no worker panicked").insert(i, result);
            });
        }
    });
    done.into_inner().expect("no worker panicked").into_values().collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub id: String,
    pub suite: String,
    pub seed: u64,
    pub state_sha256: String,
    pub entries: usize,
    pub delivered: Amounts,
    pub regenerated: Amounts,
    pub waste_g: i64,
    pub verdict: &'static str,
    #[serde(flatten)]
    pub report: CycleReport,
}

fn row(id: String, suite: &str, seed: u64, run: &Run) -> Row {
    let site = run.world.state.sites.values().next().expect("one site");
    Row {
        id,
        suite: suite.into(),
        seed,
        state_sha256: run.world.state.digest(),
        entries: run.entries.len(),
        delivered: site.exported.clone(),
        regenerated: site.regenerated.clone(),
        waste_g: site.waste_g,
        verdict: verdict(&run.report),
        report: run.report.clone(),
    }
}

/// `UNRESTORED_WITHIN_BOUND` is not a proof of impossibility.
fn verdict(r: &CycleReport) -> &'static str {
    match (r.first_failure, r.served_at_end, r.irrecoverable_at) {
        (None, ..) => "BOUNDED_SURVIVAL",
        (Some(_), true, _) => "INTERRUPTED_THEN_RESTORED",
        (_, _, Some(_)) => "PROVEN_IRRECOVERABLE",
        _ => "UNRESTORED_WITHIN_BOUND",
    }
}

fn at(tick: i64, what: Disturbance) -> Scheduled {
    Scheduled { tick, site: "shop".into(), what }
}

/// Mild mixed background: one disturbance roughly every 40 cycles.
pub fn background(seed: u64, ticks: i64) -> Vec<Scheduled> {
    let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407));
    let kinds = machine_kinds();
    let (mut tick, mut plan) = (0, vec![]);
    loop {
        tick += rng.range(500, 3_500);
        if tick >= ticks {
            return plan;
        }
        let kind = rng.pick(&kinds).to_string();
        let resource = rng.pick(&["ore", "steel", "part", "module"]).to_string();
        let (ppm, duration) = (rng.range(100_000, 500_000), rng.range(200, 1_000));
        plan.push(at(
            tick,
            match rng.range(0, 7) {
                0 => Disturbance::AssetFailure { kind, count: 1 },
                1 => Disturbance::AssetDestruction { kind, count: 1, max_generation: None },
                2 => Disturbance::StockLoss { resource, ppm },
                3 => Disturbance::ReserveLoss { resource: "ore".into(), ppm: ppm / 5 },
                4 => Disturbance::EnergyDrought { ppm, duration },
                5 => Disturbance::YieldDrop { ppm, duration },
                6 => Disturbance::WearSurge { ppm: ppm * 2, duration },
                _ => Disturbance::RegenDrop { ppm, duration },
            },
        ));
    }
}

pub const CLASSES: [&str; 8] = [
    "asset_failure",
    "asset_destruction",
    "stock_loss",
    "reserve_loss",
    "energy_drought",
    "yield_drop",
    "wear_surge",
    "regen_drop",
];

/// One shock of a class with seeded time and size: `severe` is total and
/// permanent; otherwise it is heavy but partial or temporary.
pub fn shock(class: &str, severe: bool, seed: u64) -> WorldSpec {
    let mut rng = Rng(seed.wrapping_mul(0x9FB2_1C65_1E98_DF25));
    let mut shop = Shop::default();
    let tick = rng.range(1_500, 3_500);
    let (ppm, duration) = (rng.range(700_000, PPM), rng.range(1_500, 3_500));
    let hit = |rng: &mut Rng, total: &str| -> Vec<(String, i64)> {
        if severe {
            vec![(total.to_string(), ALL)]
        } else {
            // Everything of one kind, and one of a pair.
            vec![(rng.pick(&["miner", "furnace", "gauge", "solar"]).to_string(), ALL), (total.to_string(), 1)]
        }
    };
    let what: Vec<Disturbance> = match class {
        // Without an assembler nothing can be repaired or built again.
        "asset_failure" => hit(&mut rng, "assembler")
            .into_iter()
            .map(|(kind, count)| Disturbance::AssetFailure { kind, count })
            .collect(),
        "asset_destruction" => hit(&mut rng, "lathe")
            .into_iter()
            .map(|(kind, count)| Disturbance::AssetDestruction { kind, count, max_generation: None })
            .collect(),
        "stock_loss" => {
            // Severe: the shop lives off a finite stock and loses it.
            if severe {
                (shop.ore, shop.ore_regen) = (300, 0);
            }
            let loss = if severe { PPM } else { ppm };
            let mut v: Vec<Disturbance> = ["ore", "steel", "scrap", "part", "module"]
                .iter()
                .map(|r| Disturbance::StockLoss { resource: r.to_string(), ppm: loss })
                .collect();
            if severe {
                v.push(Disturbance::ReserveLoss { resource: "ore".into(), ppm: PPM });
            }
            v
        }
        "reserve_loss" => {
            if severe {
                shop.ore_regen = 0;
            }
            vec![Disturbance::ReserveLoss { resource: "ore".into(), ppm: if severe { PPM } else { ppm } }]
        }
        "energy_drought" if severe => vec![Disturbance::EnergyDrought { ppm: PPM, duration: FOREVER }],
        "energy_drought" => vec![Disturbance::EnergyDrought { ppm, duration }],
        "yield_drop" if severe => vec![Disturbance::YieldDrop { ppm: PPM, duration: FOREVER }],
        "yield_drop" => vec![Disturbance::YieldDrop { ppm: ppm / 2, duration: duration / 3 }],
        "wear_surge" if severe => vec![Disturbance::WearSurge { ppm: 200 * PPM, duration: FOREVER }],
        "wear_surge" => vec![Disturbance::WearSurge { ppm: ppm * 2, duration: duration / 2 }],
        "regen_drop" => {
            shop.ore = 200;
            let (ppm, duration) = if severe { (PPM, FOREVER) } else { (ppm, duration) };
            vec![Disturbance::RegenDrop { ppm, duration }]
        }
        other => panic!("unknown disturbance class {other}"),
    };
    let mut spec = machine_shop(shop);
    spec.hidden.disturbances = what.into_iter().map(|w| at(tick, w)).collect();
    spec
}

fn keep(run: &Run, id: &str, out: Option<&Path>) {
    if let Some(dir) = out {
        export(&run.world, &run.entries, &dir.join(id)).expect("evidence directory is writable");
    }
}

/// Gate 3: long background runs, plus every class at both severities.
pub fn metabolism(strategy_name: &str, seeds: &[u64], horizon: i64, shock_cycles: i64, out: Option<&Path>) -> Vec<Row> {
    let calm = |seed: u64| {
        let mut spec = machine_shop(Shop::default());
        spec.hidden.disturbances = background(seed, horizon * shop_policy().cycle);
        spec
    };
    metabolism_in(&strategy(strategy_name), &CLASSES, &calm, &shock, seeds, horizon, shock_cycles, out)
}

/// The same suite for any world: `calm` gives the long run of a seed, `shock`
/// one disturbance of a class.
#[allow(clippy::too_many_arguments)]
pub fn metabolism_in(
    policy: &Policy,
    classes: &[&str],
    calm: &dyn Fn(u64) -> WorldSpec,
    shock: &dyn Fn(&str, bool, u64) -> WorldSpec,
    seeds: &[u64],
    horizon: i64,
    shock_cycles: i64,
    out: Option<&Path>,
) -> Vec<Row> {
    let mut tasks: Vec<(String, &str, u64, WorldSpec, i64)> = vec![];
    for &seed in seeds {
        tasks.push((format!("background-{seed}"), "background", seed, calm(seed), horizon));
        for class in classes {
            for severe in [false, true] {
                let suite = if severe { "total" } else { "partial" };
                tasks.push((format!("{class}-{suite}-{seed}"), suite, seed, shock(class, severe, seed), shock_cycles));
            }
        }
    }
    parallel(&tasks, |(id, suite, seed, spec, cycles)| {
        let run = execute(spec.clone(), policy, *cycles);
        keep(&run, id, out);
        row(id.clone(), suite, *seed, &run)
    })
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Milestones {
    /// Tick at which the first build of generation n+1 begins.
    pub conceived: BTreeMap<i64, i64>,
    /// Tick at which every kind has a commissioned asset of generation >= n+1.
    pub succeeded: BTreeMap<i64, i64>,
}

fn milestones(spec: WorldSpec, policy: &Policy, cycles: i64, generations: i64) -> (Run, Milestones) {
    let mut m = Milestones::default();
    let run = execute_watched(spec, policy, cycles, &mut |w| {
        let s = &w.state;
        for j in s.jobs.values().filter(|j| matches!(w.spec.recipes[&j.recipe].effect, Effect::Build { .. })) {
            let parent = j.tools.iter().map(|t| s.assets[t].generation).min().unwrap_or(0);
            m.conceived.entry(parent).or_insert(s.tick);
        }
        for n in 0..generations {
            let complete = policy.fleet.keys().all(|k| {
                s.assets.values().any(|a| a.kind == *k && a.status == AssetStatus::Available && a.generation > n)
            });
            if complete {
                m.succeeded.entry(n).or_insert(s.tick);
            }
        }
    });
    (run, m)
}

#[derive(Clone, Debug, Serialize)]
pub struct Removal {
    pub id: String,
    pub parent_generation: i64,
    pub tick: i64,
    /// Highest generation ever created in the counterfactual world.
    pub max_generation: i64,
    pub service_possible_at_end: bool,
    /// Whether the precision service no seed asset can perform is attainable.
    pub fine_service_possible_at_end: bool,
    pub state_sha256: String,
    pub report: CycleReport,
}

#[derive(Clone, Debug, Serialize)]
pub struct Generations {
    pub milestones: Milestones,
    pub initial_assets_alive: usize,
    pub complete_replacements: i64,
    pub classes: Vec<Row>,
    /// Parents destroyed as their first successor is being built.
    pub parent_removal: Vec<Removal>,
    /// Parents destroyed once a complete successor fleet is in service.
    pub successor_independence: Vec<Removal>,
    /// The same two removals in the improving world, up to the generation at
    /// which the new capability first appears.
    pub enhancing_parent_removal: Vec<Removal>,
    pub enhancing_successor_independence: Vec<Removal>,
}

fn max_generation(entries: &[Entry]) -> i64 {
    let made = entries.iter().flat_map(|e| &e.events).filter_map(|e| match e {
        crate::kernel::Event::AssetCreated { generation, .. } => Some(*generation),
        _ => None,
    });
    made.max().unwrap_or(0)
}

fn destroy(kind: &str, generation: i64) -> Disturbance {
    Disturbance::AssetDestruction { kind: kind.to_string(), count: ALL, max_generation: Some(generation) }
}

/// Rerun a world in which `what` strikes right after `tick`.
fn removal(world: &WorldSpec, id: String, n: i64, tick: i64, what: Vec<Disturbance>, out: Option<&Path>) -> Removal {
    removal_in(world, &shop_policy(), id, n, tick, what, out)
}

fn removal_in(
    world: &WorldSpec,
    policy: &Policy,
    id: String,
    n: i64,
    tick: i64,
    what: Vec<Disturbance>,
    out: Option<&Path>,
) -> Removal {
    let mut spec = world.clone();
    let strike = |what| Scheduled { tick: tick + 1, site: policy.site.clone(), what };
    spec.hidden.disturbances = what.into_iter().map(strike).collect();
    let run = execute(spec, policy, tick / policy.cycle + 200);
    keep(&run, &id, out);
    let possible = possible_with(&run.world, &policy.site, policy.exact_commissioning);
    Removal {
        id,
        parent_generation: n,
        tick,
        max_generation: max_generation(&run.entries),
        service_possible_at_end: possible.contains("serve"),
        fine_service_possible_at_end: possible.contains("serve-fine"),
        state_sha256: run.world.state.digest(),
        report: run.report,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Causality {
    /// Highest generation per world when nothing is removed.
    pub control: BTreeMap<u64, i64>,
    pub without_lathe: Vec<Removal>,
    pub without_assembler: Vec<Removal>,
    pub without_material: Vec<Removal>,
}

/// Gate 10: in randomly parameterised shops, take away one cause of
/// generation n+1 at the moment its first member is being built.
pub fn causality(seeds: &[u64], depth: i64, out: Option<&Path>) -> Causality {
    let mut c = Causality {
        control: BTreeMap::new(),
        without_lathe: vec![],
        without_assembler: vec![],
        without_material: vec![],
    };
    let worlds = parallel(seeds, |seed| {
        let mut rng = Rng(*seed);
        let spec = machine_shop(Shop {
            ore: rng.range(2_000, 8_000),
            ore_regen: rng.range(1, 3),
            copy_delta: rng.range(-10, 10),
        });
        let (run, m) = milestones(spec.clone(), &shop_policy(), 150 * depth, depth);
        (*seed, spec, m.conceived, max_generation(&run.entries))
    });
    c.control = worlds.iter().map(|w| (w.0, w.3)).collect();
    let tasks: Vec<_> = worlds
        .iter()
        .flat_map(|(seed, spec, ticks, _)| ticks.range(..depth).map(move |(n, t)| (*seed, spec, *n, *t)))
        .collect();
    let without = |label: &str, what: &(dyn Fn(i64, &WorldSpec) -> Vec<Disturbance> + Sync)| {
        parallel(&tasks, |(seed, spec, n, tick)| {
            removal(spec, format!("{label}-{seed}-{n}"), *n, *tick, what(*n, spec), out)
        })
    };
    c.without_lathe = without("lathe", &|n, _| vec![destroy("lathe", n)]);
    c.without_assembler = without("assembler", &|n, _| vec![destroy("assembler", n)]);
    c.without_material = without("material", &|_, spec| {
        let lost = |r: &String| Disturbance::StockLoss { resource: r.clone(), ppm: PPM };
        let mut what: Vec<Disturbance> = spec.resources.keys().map(lost).collect();
        what.push(Disturbance::ReserveLoss { resource: "ore".into(), ppm: PPM });
        what.push(Disturbance::RegenDrop { ppm: PPM, duration: FOREVER });
        what
    });
    c
}

/// Gate 4: ten causal generations, six reproduction classes, removals.
pub fn generations(depth: i64, cycles: i64, out: Option<&Path>) -> Generations {
    let base = Shop::default();
    let shop = Lineage {
        make: &|copy_delta, finite| {
            let (ore, ore_regen) = if finite { (100, 0) } else { (base.ore, base.ore_regen) };
            machine_shop(Shop { copy_delta, ore, ore_regen })
        },
        policy: shop_policy(),
        unbuildable: "build-gauge",
        makers: vec!["lathe", "assembler"],
        kinds: machine_kinds(),
        improving_cycles: 400,
    };
    generations_in(&shop, depth, cycles, out)
}

/// A world whose machines can be rebuilt, in the variants Gate 4 compares.
pub struct Lineage<'a> {
    /// `(precision gained per copy, finite reserves)`.
    pub make: &'a (dyn Fn(i64, bool) -> WorldSpec + Sync),
    pub policy: Policy,
    /// Build recipe withheld in the `partial` variant.
    pub unbuildable: &'a str,
    /// Kinds whose loss stops all building.
    pub makers: Vec<&'a str>,
    pub kinds: Vec<&'a str>,
    /// Cycles over which the improving world is followed.
    pub improving_cycles: i64,
}

pub fn generations_in(world: &Lineage, depth: i64, cycles: i64, out: Option<&Path>) -> Generations {
    let policy = world.policy.clone();
    let site = policy.site.clone();
    let (main, m) = milestones((world.make)(0, false), &policy, cycles, depth);
    keep(&main, "full", out);
    let initial_assets_alive = main.world.state.assets.values().filter(|a| a.generation == 0).count();
    let complete_replacements = main.report.min_generation.values().copied().min().unwrap_or(0);

    let mut partial = (world.make)(0, false);
    partial.sites.get_mut(&site).expect("the site").authorized.remove(world.unbuildable);
    let variants = [
        ("functionally-equivalent", (world.make)(0, false), 400),
        ("degrading", (world.make)(-40, false), cycles),
        ("partial", partial, cycles),
        ("failing", (world.make)(0, true), 400),
    ];
    let mut classes = vec![row("full".into(), "full", 0, &main)];
    classes.extend(parallel(&variants, |(name, spec, cycles)| {
        let run = execute(spec.clone(), &policy, *cycles);
        keep(&run, name, out);
        row(name.to_string(), name, 0, &run)
    }));
    // Improvement: after 400 ordinary cycles, contract a service that no seed
    // lathe is precise enough to perform. The control inherits precision only.
    classes.extend(parallel(&[("enhancing", 20), ("enhancing-control", 0)], |(name, delta)| {
        let mut w = World::new((world.make)(*delta, false)).expect("valid");
        assert!(w.state.assets.values().all(|a| a.precision < 900), "no seed asset may qualify");
        let mut entries = vec![];
        run(&mut w, &policy, 400, &mut entries, &mut |_| {});
        let fine = Policy { service: "serve-fine".into(), since: 400, ..policy.clone() };
        let report = run(&mut w, &fine, 200, &mut entries, &mut |_| {});
        let run = Run { world: w, entries, report };
        keep(&run, name, out);
        row(name.to_string(), name, 0, &run)
    }));

    let better = (world.make)(20, false);
    let (_, improving) = milestones(better.clone(), &policy, world.improving_cycles, IMPROVED);
    let remove = |spec: &WorldSpec, label: &str, ticks: &BTreeMap<i64, i64>, depth: i64, kinds: &[&str]| {
        let tasks: Vec<(i64, i64)> = ticks.iter().filter(|(n, _)| **n < depth).map(|(n, t)| (*n, *t)).collect();
        parallel(&tasks, |(n, tick)| {
            let what = kinds.iter().map(|k| destroy(k, *n)).collect();
            removal_in(spec, &policy, format!("{label}-{n}"), *n, *tick, what, out)
        })
    };
    let (makers, everything) = (world.makers.clone(), world.kinds.clone());
    let main_world = (world.make)(0, false);
    Generations {
        parent_removal: remove(&main_world, "parent-removal", &m.conceived, depth, &makers),
        successor_independence: remove(&main_world, "successor-independence", &m.succeeded, depth, &everything),
        enhancing_parent_removal: remove(&better, "enhancing-parent-removal", &improving.conceived, IMPROVED, &makers),
        enhancing_successor_independence: remove(
            &better,
            "enhancing-successor-independence",
            &improving.succeeded,
            IMPROVED,
            &everything,
        ),
        milestones: m,
        initial_assets_alive,
        complete_replacements,
        classes,
    }
}
