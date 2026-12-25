// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Random industrial networks and random command streams for differential
//! testing. Refused commands are recorded too: the reference must refuse them.

use crate::invariants::audit;
use crate::kernel::{canonical, Command, Consignment, Entry, World};
use crate::spec::*;
use crate::store::Checkpoint;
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
    let resources: BTreeMap<_, _> =
        res.iter().map(|n| (n.clone(), ResourceSpec { unit: "u".into(), mass_g: r.range(1, 900) })).collect();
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
            duration: r.range(1, 12),
            yield_ppm: if r.range(0, 1) == 0 { PPM } else { r.range(300_000, PPM) },
            grade_delta: r.range(-60, 60),
            max_grade: r.range(500, 1_000),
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

pub fn case(seed: u64, steps: i64) -> Case {
    let spec = random_world(seed);
    let mut world = World::new(spec.clone()).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
    let mut rng = Rng(seed ^ 0x5DEE_CE66);
    let mut attempts = vec![];
    for serial in 1..=steps {
        let command = random_command(&world, &mut rng, serial);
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
pub fn campaign(seeds: &[u64], steps: i64, dir: &Path) -> Campaign {
    std::fs::create_dir_all(dir).expect("evidence directory is writable");
    let shards: Vec<(usize, Vec<u64>)> =
        (0..8).map(|n| (n, seeds.iter().skip(n).step_by(8).copied().collect())).collect();
    let parts = crate::experiments::parallel(&shards, |(n, seeds)| {
        let (mut text, mut accepted, mut refused) = (String::new(), BTreeMap::<String, usize>::new(), 0);
        for &seed in seeds {
            let c = case(seed, steps);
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
