// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Random industrial networks and random command streams for differential
//! testing. Refused commands are recorded too: the reference must refuse them.

use crate::invariants::audit;
use crate::kernel::{canonical, Command, Consignment, Entry, World};
use crate::spec::*;
use crate::store::{Checkpoint, Delivery, DurableWorld};
use crate::worlds::Rng;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn some(rng: &mut Rng, names: &[String], most: i64, qty: i64) -> Amounts {
    (0..rng.range(0, most)).map(|_| (rng.pick(names).clone(), rng.range(1, qty))).collect()
}

/// A valid world with 1-3 sites, arbitrary topology and every kernel feature.
pub fn random_world(seed: u64) -> WorldSpec {
    let mut rng = Rng(seed.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let r = &mut rng;
    let names = |p: &str, n: i64| -> Vec<String> { (0..n).map(|i| format!("{p}{i}")).collect() };
    let count = r.range(3, 8);
    let res = names("r", count);
    let resources: BTreeMap<_, _> = res
        .iter()
        .map(|n| (n.clone(), ResourceSpec { unit: "u".into(), mass_g: r.range(1, 900), energy: 0 }))
        .collect();
    let count = r.range(2, 4);
    let kind_names = names("k", count);
    let caps = names("c", 3);
    let weigh = |a: &Amounts| -> i64 { a.iter().map(|(x, n)| resources[x].mass_g * n).sum() };
    let (mut kinds, mut recipes) = (BTreeMap::new(), BTreeMap::new());
    let mut bills = BTreeMap::new();
    for k in &kind_names {
        let mut bill = some(r, &res, 3, 3);
        bill.insert(res[0].clone(), r.range(1, 3));
        let effects = [AxisEffect::Life, AxisEffect::Speed, AxisEffect::Energy, AxisEffect::Generation];
        let axes = (0..r.range(1, 3)).map(|i| {
            let axis = AxisSpec {
                effect: *r.pick(&effects),
                max_level: r.range(1, 3),
                gain_pct: r.range(5, 60),
                added_inputs: some(r, &res, 2, 2),
                added_energy: r.range(0, 9),
            };
            (format!("a{i}"), axis)
        });
        let axes = axes.collect();
        let kind = KindSpec {
            mass_g: weigh(&bill),
            space: r.range(0, 3),
            slots: r.range(1, 3),
            life: r.range(5, 60),
            fatigue: r.range(0, 9),
            ageing: r.range(0, 3),
            capabilities: caps.iter().filter(|_| r.range(0, 2) > 0).cloned().collect(),
            generates: r.range(0, 20),
            stores: r.range(0, 200),
            haul_g: r.range(0, 9_000),
            axes,
            provides: Amounts::new(),
        };
        kinds.insert(k.clone(), kind);
        bills.insert(k.clone(), bill);
    }
    for i in 0..r.range(8, 24) {
        let kind = r.pick(&kind_names).clone();
        let effect = match r.range(0, 11) {
            0 | 1 => Effect::Build { kind: kind.clone() },
            2 | 3 => Effect::Commission { kind: kind.clone() },
            4 => Effect::Repair { kind: kind.clone(), restore: r.range(1, 60) },
            5 => Effect::Scrap { kind: kind.clone() },
            6 => Effect::Research { kind: kind.clone() },
            7 => Effect::Validate { kind: kind.clone() },
            _ => Effect::Transform,
        };
        let mut inputs = some(r, &res, 3, 4);
        let extracts = if matches!(effect, Effect::Transform) { some(r, &res, 2, 4) } else { Amounts::new() };
        let mut available = weigh(&extracts);
        if matches!(effect, Effect::Build { .. }) {
            inputs = bills[&kind].clone();
        } else {
            available += weigh(&inputs);
        }
        if matches!(effect, Effect::Scrap { .. }) {
            available += kinds[&kind].mass_g;
        }
        let mut outputs = Amounts::new();
        for o in some(r, &res, 3, 4) {
            let m = resources[&o.0].mass_g * o.1;
            if m <= available {
                available -= m;
                outputs.insert(o.0, o.1);
            }
        }
        let uses = (0..r.range(0, 2)).map(|_| Use {
            capability: r.pick(&caps).clone(),
            min_precision: r.range(0, 700),
            wear: r.range(0, 4),
            sets_grade: r.range(0, 1) == 1,
        });
        let uses = uses.collect();
        let recipe = RecipeSpec {
            exports: matches!(effect, Effect::Transform) && r.range(0, 5) == 0,
            effect,
            inputs,
            min_grade: if r.range(0, 3) == 0 { r.range(0, 600) } else { 0 },
            extracts,
            outputs,
            waste_g: available,
            uses,
            energy: r.range(0, 40),
            releases: 0,
            duration: r.range(1, 12),
            yield_ppm: if r.range(0, 1) == 0 { PPM } else { r.range(300_000, PPM) },
            grade_delta: r.range(-60, 60),
            max_grade: r.range(500, 1_000),
            occupies: Amounts::new(),
        };
        recipes.insert(format!("p{i}"), recipe);
    }
    let count = r.range(1, 3);
    let site_names = names("s", count);
    let mut sites = BTreeMap::new();
    for s in &site_names {
        let assets: Vec<SeedAsset> = (0..r.range(2, 7))
            .map(|_| SeedAsset { kind: r.pick(&kind_names).clone(), precision: r.range(300, 1_000) })
            .collect();
        let store = r.range(100, 900);
        let reserves = res.iter().filter(|_| r.draw().is_multiple_of(2)).cloned().collect::<Vec<_>>();
        let site = SiteSpec {
            space: assets.iter().map(|a| kinds[&a.kind].space).sum::<i64>() + r.range(0, 9),
            energy: r.range(0, store),
            energy_store: store,
            energy_inflow: r.range(0, 60),
            reserves: reserves
                .into_iter()
                .map(|n| {
                    let capacity = r.range(1, 200);
                    (n, ReserveSpec { amount: r.range(0, capacity), capacity, regen: r.range(0, 3) })
                })
                .collect(),
            inventory: res.iter().map(|n| (n.clone(), r.range(0, 40))).collect(),
            inventory_grade: r.range(300, 1_000),
            assets,
            authorized: recipes.keys().filter(|_| r.range(0, 9) > 0).cloned().collect(),
            infrastructure: Amounts::new(),
            budgets: BTreeMap::new(),
        };
        sites.insert(s.clone(), site);
    }
    let mut links = vec![];
    for from in &site_names {
        for to in site_names.iter().filter(|t| *t != from) {
            links.push(LinkSpec {
                from: from.clone(),
                to: to.clone(),
                delay: r.range(1, 20),
                energy_per_kg: r.range(0, 5),
            });
        }
    }
    let mut disturbances: Vec<Scheduled> = (0..r.range(0, 12))
        .map(|_| {
            let (kind, resource) = (r.pick(&kind_names).clone(), r.pick(&res).clone());
            let (ppm, duration, count) = (r.range(0, PPM), r.range(1, 80), r.range(1, 3));
            let what = match r.range(0, 8) {
                0 => Disturbance::AssetFailure { kind, count },
                1 => Disturbance::AssetDestruction {
                    kind,
                    count,
                    max_generation: [None, Some(0)][r.range(0, 1) as usize],
                },
                2 => Disturbance::StockLoss { resource, ppm },
                3 => Disturbance::ReserveLoss { resource, ppm },
                4 => Disturbance::EnergyDrought { ppm, duration },
                5 => Disturbance::YieldDrop { ppm, duration },
                6 => Disturbance::WearSurge { ppm: ppm * 4, duration },
                7 => Disturbance::RegenDrop { ppm, duration },
                _ => Disturbance::LinkOutage { to: r.pick(&site_names).clone(), duration },
            };
            Scheduled { tick: r.range(1, 400), site: r.pick(&site_names).clone(), what }
        })
        .collect();
    disturbances.sort_by_key(|d| d.tick);
    let truth_pct = kinds
        .iter()
        .flat_map(|(k, v)| v.axes.keys().map(move |a| format!("{k}/{a}")))
        .map(|key| (key, r.range(-50, 200)))
        .collect();
    WorldSpec {
        schema: SCHEMA.into(),
        name: format!("fuzz-{seed}"),
        epoch: r.range(10, 60),
        resources,
        kinds,
        recipes,
        sites,
        links,
        hidden: Hidden { disturbances, truth_pct },
    }
}

/// Usually plausible, sometimes nonsensical.
pub fn random_command(world: &World, r: &mut Rng, serial: i64) -> Command {
    let (spec, s) = (&*world.spec, &world.state);
    let ids: Vec<u64> = s.assets.keys().copied().collect();
    let site_names: Vec<&String> = spec.sites.keys().collect();
    let site = (*r.pick(&site_names)).clone();
    let anyone = |r: &mut Rng| if ids.is_empty() { 0 } else { *r.pick(&ids) };
    match r.range(0, 9) {
        0 | 1 => Command::Advance { to: s.tick + r.range(if serial % 50 == 0 { 0 } else { 1 }, 9) },
        2 if !spec.links.is_empty() => {
            let mut legs = vec![];
            for _ in 0..r.range(1, 2) {
                let l = r.pick(&spec.links);
                let local: Vec<u64> = ids.iter().filter(|i| s.assets[i].site == l.from).copied().collect();
                let one = |r: &mut Rng| if local.is_empty() { 0 } else { *r.pick(&local) };
                let names: Vec<String> = s.sites[&l.from].lots.keys().cloned().collect();
                let (vehicle, extra, cargo) = (one(r), one(r), r.range(0, 1) == 1);
                legs.push(Consignment {
                    from: l.from.clone(),
                    to: l.to.clone(),
                    vehicle,
                    resources: if names.is_empty() { Amounts::new() } else { some(r, &names, 2, 9) },
                    assets: if cargo { vec![extra] } else { vec![] },
                });
            }
            Command::Ship { legs }
        }
        _ => {
            let recipes: Vec<&String> = spec.recipes.keys().collect();
            let recipe = (*r.pick(&recipes)).clone();
            let rec = &spec.recipes[&recipe];
            let mut used = BTreeSet::new();
            let mut tools = vec![];
            for u in &rec.uses {
                let able = ids.iter().find(|i| {
                    let a = &s.assets[i];
                    a.site == site && !used.contains(*i) && spec.kinds[&a.kind].capabilities.contains(&u.capability)
                });
                let id = if r.range(0, 9) == 0 { anyone(r) } else { able.copied().unwrap_or_else(|| anyone(r)) };
                used.insert(id);
                tools.push(id);
            }
            if let Effect::Research { kind } = &rec.effect {
                let levels = spec.kinds[kind].axes.iter().filter(|_| r.draw().is_multiple_of(2));
                let levels: Vec<_> = levels.map(|(a, x)| (a.clone(), x.max_level)).collect();
                let levels: Amounts =
                    levels.into_iter().map(|(a, most)| (a, r.range(1, most + (serial % 20 == 0) as i64))).collect();
                let known: Vec<String> = s.designs.keys().cloned().collect();
                let parent = (!known.is_empty() && r.range(0, 1) == 1).then(|| r.pick(&known).clone());
                return Command::Research { site, recipe, tools, design: format!("d{serial}"), levels, parent };
            }
            let target = rec.effect.target_kind().map(|k| {
                let fits: Vec<u64> =
                    ids.iter().filter(|i| s.assets[i].kind == k && s.assets[i].site == site).copied().collect();
                if fits.is_empty() || r.range(0, 9) == 0 {
                    anyone(r)
                } else {
                    *r.pick(&fits)
                }
            });
            let known: Vec<String> = s.designs.keys().cloned().collect();
            let build = matches!(rec.effect, Effect::Build { .. });
            let design = (build && !known.is_empty() && r.range(0, 2) > 0).then(|| r.pick(&known).clone());
            Command::Start { site, recipe, tools, target, design }
        }
    }
}

#[derive(Serialize)]
pub struct Attempt {
    pub command: Command,
    /// `None` when the kernel refused.
    pub entry: Option<Entry>,
}

#[derive(Serialize)]
pub struct Case {
    pub seed: u64,
    pub spec: WorldSpec,
    pub attempts: Vec<Attempt>,
    pub checkpoint: Checkpoint,
}

/// A random world whose first kind has a complete, affordable design chain.
fn deep_world(seed: u64) -> WorldSpec {
    let mut spec = random_world(seed);
    let kind = "k0".to_string();
    let build = Effect::Build { kind: kind.clone() };
    // The kind's own mass is a bill of whole pieces, so one recipe can state it.
    let template = spec.recipes.values().next().expect("recipes").clone();
    let plain = |effect: Effect| RecipeSpec {
        effect,
        inputs: Amounts::new(),
        min_grade: 0,
        extracts: Amounts::new(),
        outputs: Amounts::new(),
        exports: false,
        waste_g: 0,
        uses: vec![],
        energy: 3,
        releases: 0,
        ..template.clone()
    };
    let mut chain = vec![
        ("research", plain(Effect::Research { kind: kind.clone() })),
        ("validate", plain(Effect::Validate { kind: kind.clone() })),
        ("commission", plain(Effect::Commission { kind: kind.clone() })),
    ];
    // Two machines of one kind but unequal design, at exactly the precision needed.
    let hand = Use { capability: "pair".into(), min_precision: 500, wear: 1, sets_grade: false };
    let speck: Amounts = [("speck".to_string(), 1)].into();
    let pair = RecipeSpec {
        uses: vec![hand.clone(), hand],
        energy: 90,
        releases: 0,
        grade_delta: -1_000,
        inputs: speck.clone(),
        outputs: speck,
        yield_ppm: PPM,
        ..plain(Effect::Transform)
    };
    let mut make = plain(build);
    let mass = spec.kinds[&kind].mass_g;
    let (r, unit) = spec.resources.iter().next().map(|(r, v)| (r.clone(), v.mass_g)).expect("resources");
    let pieces = mass / unit + 1;
    make.waste_g = pieces * unit - mass;
    make.inputs.insert(r, pieces);
    let duet = RecipeSpec { uses: pair.uses.clone(), duration: 2, ..make.clone() };
    chain.extend([("pair", pair), ("duet", duet), ("make", make)]);
    for (name, recipe) in chain {
        spec.recipes.insert(format!("chain-{name}"), recipe);
        for site in spec.sites.values_mut() {
            site.authorized.insert(format!("chain-{name}"));
        }
    }
    let first = spec.kinds.get_mut(&kind).expect("first kind");
    first.capabilities.insert("pair".into());
    first.slots = first.slots.max(2);
    spec.resources.insert("speck".into(), ResourceSpec { unit: "u".into(), mass_g: 1, energy: 0 });
    for site in spec.sites.values_mut() {
        site.inventory.insert("speck".into(), 2_500);
        site.assets.iter_mut().filter(|a| a.kind == kind).for_each(|a| a.precision = 500);
    }
    if seed.is_multiple_of(5) {
        // Free roads out of sites that have nothing left to pay with.
        spec.links.iter_mut().for_each(|l| l.energy_per_kg = 0);
    }
    // Defaults that only show in toolless, long or extreme jobs.
    let make = spec.recipes.get_mut("chain-make").expect("added above");
    (make.duration, make.energy) = (150, 150);
    make.grade_delta = if seed.is_multiple_of(3) { -1_000 } else { 0 };
    let mut rng = Rng(seed ^ 0x0B0E);
    let r = &mut rng;
    // Boundary values are where off-by-one errors live.
    for recipe in spec.recipes.values_mut() {
        recipe.min_grade = recipe.min_grade / 100 * 100;
    }
    for site in spec.sites.values_mut() {
        site.space += 12;
        site.energy_store += 1_000;
        site.energy = if seed.is_multiple_of(5) { 0 } else { site.energy + 1_000 };
        site.inventory_grade = site.inventory_grade / 100 * 100;
        for (i, n) in site.inventory.values_mut().enumerate() {
            *n = if i == 0 { *n + 90 } else { *r.pick(&[0, 1, *n, *n + 60]) };
        }
    }
    for (i, kind) in spec.kinds.values_mut().enumerate() {
        // One gram of slack separates the heaviest cargo from an overload.
        kind.haul_g = if i == 0 { unit * r.range(1, 6) } else { kind.haul_g };
        if seed.is_multiple_of(4) {
            kind.life = 5;
        }
    }
    spec.hidden.truth_pct.retain(|_, _| r.range(0, 2) > 0);
    // Some designs are ruinous enough to reach every clamp.
    spec.hidden.truth_pct.values_mut().for_each(|t| *t = if r.range(0, 3) == 0 { -900 } else { *t });
    for d in &mut spec.hidden.disturbances {
        let edge = *r.pick(&[None, Some(0), Some(PPM)]);
        let short = r.range(0, 3) == 0;
        match &mut d.what {
            Disturbance::AssetFailure { count, .. } | Disturbance::AssetDestruction { count, .. } if short => {
                *count = 0
            }
            Disturbance::StockLoss { ppm, .. } | Disturbance::ReserveLoss { ppm, .. } => *ppm = edge.unwrap_or(*ppm),
            Disturbance::EnergyDrought { ppm, duration }
            | Disturbance::YieldDrop { ppm, duration }
            | Disturbance::WearSurge { ppm, duration }
            | Disturbance::RegenDrop { ppm, duration } => {
                *ppm = edge.unwrap_or(*ppm);
                *duration = if short { 0 } else { *duration };
            }
            _ => {}
        }
    }
    spec
}

/// A deep world whose sites have limited infrastructure and budgets.
fn limited_world(seed: u64) -> WorldSpec {
    let mut spec = deep_world(seed);
    let mut rng = Rng(seed ^ 0x51_7E57);
    let r = &mut rng;
    const SERVICES: [&str; 2] = ["crane", "grid"];
    let draw = |r: &mut Rng, least: i64, most: i64| -> Amounts {
        let picked: Vec<&str> = SERVICES.into_iter().filter(|_| r.draw().is_multiple_of(2)).collect();
        picked.into_iter().map(|x| (x.to_string(), r.range(least, most))).collect()
    };
    for recipe in spec.recipes.values_mut() {
        recipe.occupies = draw(r, 0, 2);
    }
    for kind in spec.kinds.values_mut() {
        kind.provides = draw(r, 1, 2);
    }
    let recipes = spec.recipes.clone();
    let names: Vec<String> = recipes.keys().cloned().collect();
    for site in spec.sites.values_mut() {
        site.infrastructure = draw(r, 0, 4);
        for _ in 0..r.range(0, 4) {
            let name = r.pick(&names);
            let recipe = &recipes[name];
            // A whole number of batches, so that spending can end exactly there.
            let batches = r.range(1, 12);
            let own = |a: &Amounts, verb: &str| a.iter().next().map(|(x, n)| (format!("{verb}/{x}"), *n));
            let meter = match r.range(0, 3) {
                0 => Some(("energy".to_string(), 3 * recipe.energy)),
                1 => own(&recipe.inputs, "consume"),
                2 => own(&recipe.extracts, "extract"),
                _ => Some((format!("start/{name}"), 1)),
            };
            let period = *r.pick(&[0, 7, 30, 100]);
            if let Some((meter, unit)) = meter {
                site.budgets.insert(meter, BudgetSpec { limit: unit * batches, period });
            }
        }
    }
    spec
}

/// Put a plausible job in line, whether or not it could start now.
fn queue(world: &World, r: &mut Rng, serial: i64) -> Command {
    let likely = r.range(0, 1) == 0;
    for _ in 0..12 {
        let wish = if likely { steered_command(world, r, serial) } else { random_command(world, r, serial) };
        if let Command::Start { site, recipe, tools, target, design } = wish {
            return Command::Order { site, recipe, tools, target, design };
        }
    }
    Command::Advance { to: world.state.tick + 1 }
}

/// Break one structural expectation of an otherwise plausible command.
fn mangle(world: &World, command: Command, r: &mut Rng) -> Command {
    let anyone = world.state.assets.keys().next_back().copied();
    match command {
        Command::Order { site, recipe, tools, target, design } => {
            let start = mangle(world, Command::Start { site, recipe, tools, target, design }, r);
            let Command::Start { site, recipe, tools, target, design } = start else { unreachable!() };
            Command::Order { site, recipe, tools, target, design }
        }
        Command::Start { site, mut recipe, mut tools, mut target, mut design } => {
            match r.range(0, 4) {
                0 => drop(tools.pop()),
                1 => tools.extend(anyone),
                2 => target = if target.is_some() { None } else { anyone },
                3 => design = world.state.designs.keys().next().cloned(),
                _ => recipe = "chain-research".into(),
            }
            Command::Start { site, recipe, tools, target, design }
        }
        Command::Research { site, tools, design, levels, parent, .. } => {
            Command::Research { site, recipe: "chain-make".into(), tools, design, levels, parent }
        }
        Command::Ship { mut legs } => {
            match r.range(0, 3) {
                0 => legs.clear(),
                1 => legs[0].to = legs[0].from.clone(),
                2 => legs[0].resources.values_mut().for_each(|n| *n = -*n),
                _ => legs[0].resources.values_mut().for_each(|n| *n = 0),
            }
            Command::Ship { legs }
        }
        other => other,
    }
}

/// The oldest and the newest machine of the first kind, working together.
fn pair(world: &World, r: &mut Rng) -> Option<Command> {
    let site = (*r.pick(&world.spec.sites.keys().collect::<Vec<_>>())).clone();
    let mut able = world.state.assets.iter().filter(|(_, a)| a.kind == "k0" && a.site == site).map(|(id, _)| *id);
    let tools = vec![able.next()?, able.next_back()?];
    let recipe = if r.range(0, 1) == 0 { "chain-pair" } else { "chain-duet" };
    Some(Command::Start { site, recipe: recipe.into(), tools, target: None, design: None })
}

/// The heaviest single-resource load a vehicle may legally carry, or one more.
fn full_load(world: &World, r: &mut Rng) -> Option<Command> {
    let (spec, s) = (&*world.spec, &world.state);
    let l = if spec.links.is_empty() { return None } else { r.pick(&spec.links) };
    let (vehicle, a) = s.assets.iter().find(|(id, a)| a.site == l.from && a.kind == "k0" && s.load(**id) == 0)?;
    let (name, unit) = spec.resources.iter().next().map(|(n, v)| (n.clone(), v.mass_g))?;
    let most = spec.kinds[&a.kind].haul_g / unit + r.range(0, 1);
    // One gram, and one gram past a whole kilogram.
    let light = *r.pick(&[1, 1_001]);
    let resources = if r.range(0, 2) == 0 { [("speck".into(), light)].into() } else { [(name, most)].into() };
    let leg = Consignment { from: l.from.clone(), to: l.to.clone(), vehicle: *vehicle, resources, assets: vec![] };
    Some(Command::Ship { legs: vec![leg] })
}

/// Prefer commands the kernel accepts, and among those the rarest effect, so
/// that long causal chains such as research, prototype, validation occur.
fn steered_command(world: &World, r: &mut Rng, serial: i64) -> Command {
    let rarity = |c: &Command| match c {
        Command::Start { recipe, design, .. } => match (&world.spec.recipes[recipe].effect, design) {
            (Effect::Validate { .. }, _) => 6,
            (Effect::Build { .. }, Some(_)) => 5,
            (Effect::Commission { .. }, _) => 4,
            (Effect::Repair { .. } | Effect::Scrap { .. }, _) => 2,
            _ => 1,
        },
        Command::Research { .. } => 3,
        Command::Ship { .. } => 2,
        Command::Advance { .. } | Command::Order { .. } | Command::Cancel { .. } => 0,
    };
    let tries: Vec<Command> = (0..16).map(|_| random_command(world, r, serial)).collect();
    let accepted =
        tries.iter().filter(|c| !matches!(c, Command::Advance { .. }) && world.clone().apply((*c).clone()).is_ok());
    accepted.max_by_key(|c| rarity(c)).unwrap_or(&tries[0]).clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Random worlds, random commands.
    Plain,
    /// Three commands in four are steered towards rare effects.
    Deep,
    /// `Deep` with infrastructure, budgets and waiting orders.
    Limited,
}

impl Mode {
    pub fn of(name: &str) -> Option<Mode> {
        [("fuzz", Mode::Plain), ("deep-fuzz", Mode::Deep), ("limited-fuzz", Mode::Limited)]
            .into_iter()
            .find_map(|(n, m)| (n == name).then_some(m))
    }
}

pub fn case(seed: u64, steps: i64) -> Case {
    generate(seed, steps, Mode::Plain)
}

pub fn generate(seed: u64, steps: i64, mode: Mode) -> Case {
    let spec = match mode {
        Mode::Plain => random_world(seed),
        Mode::Deep => deep_world(seed),
        Mode::Limited => limited_world(seed),
    };
    let mut world = World::new(spec.clone()).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    let mut rng = Rng(seed ^ 0x5DEE_CE66);
    let mut attempts = vec![];
    for serial in 1..=steps {
        let command = match serial % 8 {
            _ if mode == Mode::Plain => random_command(&world, &mut rng, serial),
            // Without orders time jumps from event to event.
            1 | 2 if mode == Mode::Limited && !seed.is_multiple_of(4) => queue(&world, &mut rng, serial),
            4 if mode == Mode::Limited && serial % 3 == 0 => {
                let waiting: Vec<u64> = world.state.orders.keys().copied().collect();
                let order = if waiting.is_empty() { 0 } else { *rng.pick(&waiting) };
                Command::Cancel { order }
            }
            7 if mode == Mode::Limited && serial % 5 == 0 && !seed.is_multiple_of(4) => {
                let order = queue(&world, &mut rng, serial);
                mangle(&world, order, &mut rng)
            }
            0 => random_command(&world, &mut rng, serial),
            3 => full_load(&world, &mut rng).unwrap_or(Command::Advance { to: world.state.tick + 1 }),
            6 => pair(&world, &mut rng).unwrap_or(Command::Advance { to: world.state.tick + 1 }),
            5 => {
                let base = steered_command(&world, &mut rng, serial);
                mangle(&world, base, &mut rng)
            }
            _ => steered_command(&world, &mut rng, serial),
        };
        let entry = world.apply(command.clone()).ok();
        let broken = audit(&world);
        assert!(broken.is_empty(), "seed {seed} step {serial}: {broken:?}");
        attempts.push(Attempt { command, entry });
    }
    Case { seed, spec, attempts, checkpoint: Checkpoint::of(&world) }
}

#[derive(Serialize)]
pub struct Campaign {
    pub cases: usize,
    pub accepted: BTreeMap<String, usize>,
    pub refused: usize,
    pub invariant_violations: usize,
}

/// One JSON case per line, split across eight files.
pub fn campaign(seeds: &[u64], steps: i64, mode: Mode, dir: &Path) -> Campaign {
    std::fs::create_dir_all(dir).expect("evidence directory is writable");
    let shards: Vec<(usize, Vec<u64>)> =
        (0..8).map(|n| (n, seeds.iter().skip(n).step_by(8).copied().collect())).collect();
    let parts = crate::experiments::parallel(&shards, |(n, seeds)| {
        let (mut text, mut accepted, mut refused) = (String::new(), BTreeMap::<String, usize>::new(), 0);
        for &seed in seeds {
            let c = generate(seed, steps, mode);
            for a in &c.attempts {
                match &a.entry {
                    None => refused += 1,
                    Some(e) => {
                        for event in &e.events {
                            let name = serde_json::to_value(event).expect("event");
                            let name = name.as_object().and_then(|o| o.keys().next().cloned()).expect("tagged");
                            *accepted.entry(name).or_default() += 1;
                        }
                    }
                }
            }
            text.push_str(&canonical(&c));
            text.push('\n');
        }
        std::fs::write(dir.join(format!("shard-{n}.jsonl")), text).expect("shard");
        (accepted, refused)
    });
    let mut total = Campaign { cases: seeds.len(), accepted: BTreeMap::new(), refused: 0, invariant_violations: 0 };
    for (accepted, refused) in parts {
        total.refused += refused;
        for (k, n) in accepted {
            *total.accepted.entry(k).or_default() += n;
        }
    }
    total
}

#[derive(serde::Deserialize)]
struct Script {
    spec: WorldSpec,
    commands: Vec<Command>,
}

/// Execute hand-written or reduced command lists, one JSON script per line.
pub fn rerun(scripts: &str) -> Result<Vec<Case>, String> {
    let one = |(i, line): (usize, &str)| {
        let script: Script = serde_json::from_str(line).map_err(|e| format!("script {i}: {e}"))?;
        let mut world = World::new(script.spec.clone())?;
        let attempts = script.commands.into_iter().map(|command| {
            let entry = world.apply(command.clone()).ok();
            Attempt { command, entry }
        });
        let attempts = attempts.collect();
        Ok(Case { seed: i as u64, spec: script.spec, attempts, checkpoint: Checkpoint::of(&world) })
    };
    scripts.lines().enumerate().map(one).collect()
}

#[derive(Default, Serialize)]
pub struct Crashes {
    pub injected: usize,
    /// Crashes that left a partly written record.
    pub torn: usize,
    pub recovered_exactly: usize,
    pub duplicates_ignored: usize,
    pub damaged_journals: usize,
    pub damage_refused: usize,
    pub failures: Vec<String>,
}

/// Kill the writer at a random byte, recover, redeliver everything, compare
/// with the uninterrupted run; then flip one byte and demand a refusal.
pub fn crashes(seeds: &[u64], steps: i64, mode: Mode, dir: &Path) -> Result<Crashes, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join("journal.jsonl");
    let write = |bytes: &[u8]| std::fs::write(&path, bytes).map_err(|e| e.to_string());
    let mut out = Crashes::default();
    for &seed in seeds {
        let case = generate(seed, steps, mode);
        let entries: Vec<Entry> = case.attempts.into_iter().filter_map(|a| a.entry).collect();
        let lines: Vec<String> = entries.iter().map(|e| serde_json::to_string(e).expect("entry") + "\n").collect();
        let bytes = lines.concat().into_bytes();
        let mut rng = Rng(seed ^ 0xC7A5);
        let cut = rng.range(0, bytes.len() as i64) as usize;
        write(&bytes[..cut])?;
        let whole = bytes[..cut].iter().filter(|b| **b == b'\n').count();
        out.injected += 1;
        out.torn += usize::from(cut > 0 && bytes[cut - 1] != b'\n');
        let recover = || -> Result<usize, String> {
            let mut durable = DurableWorld::open(&path, case.spec.clone())?;
            if durable.world.seq as usize != whole {
                return Err(format!("recovered {} of {whole} durable entries", durable.world.seq));
            }
            let mut ignored = 0;
            // The client cannot know what was committed, so it resends it all.
            for e in &entries {
                match durable.submit(e.seq, e.command.clone())? {
                    Delivery::Duplicate => ignored += 1,
                    Delivery::Applied(got) if got != *e => return Err(format!("entry {} differs", e.seq)),
                    Delivery::Applied(_) => {}
                }
            }
            drop(durable);
            let again = DurableWorld::open(&path, case.spec.clone())?;
            if Checkpoint::of(&again.world) != case.checkpoint {
                return Err("final state differs".into());
            }
            Ok(ignored)
        };
        match recover() {
            Ok(ignored) => {
                (out.recovered_exactly, out.duplicates_ignored) =
                    (out.recovered_exactly + 1, out.duplicates_ignored + ignored)
            }
            Err(why) => out.failures.push(format!("seed {seed}: {why}")),
        }
        // Any digit changed inside a committed record is damage, not a crash.
        let digits: Vec<usize> = (0..bytes.len()).filter(|i| bytes[*i].is_ascii_digit()).collect();
        if !digits.is_empty() {
            let mut damaged = bytes;
            let i = *rng.pick(&digits);
            damaged[i] = b'0' + (damaged[i] - b'0' + 1) % 10;
            write(&damaged)?;
            out.damaged_journals += 1;
            match DurableWorld::open(&path, case.spec.clone()) {
                Err(_) => out.damage_refused += 1,
                Ok(_) => out.failures.push(format!("seed {seed}: damaged journal accepted at byte {i}")),
            }
        }
    }
    std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    Ok(out)
}
