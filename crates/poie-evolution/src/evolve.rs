// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Endogenous technology (Gate 6): five strategies run the same shop under the
//! same disturbances. Improving a machine costs research, a prototype, a test
//! and the machine time all of that displaces; the kernel charges every bit.
//! A strategy sees the public world, its own journal and its own measurements.

use crate::experiments::{background, export, parallel};
use crate::kernel::{AssetStatus, Command, DesignStatus, Entry, Event, World};
use crate::planner::{run, Policy, Project};
use crate::spec::{Amounts, AxisEffect, Effect, Scheduled, WorldSpec};
use crate::worlds::{evolving_shop, strategy, Rng};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

pub const STRATEGIES: [&str; 5] = ["fixed", "expansion", "maintenance", "random-design", "evolution"];
/// Cycles of its own journal a strategy looks back on.
const WINDOW: i64 = 40;
/// Smallest expected relative improvement worth a project.
const WORTHWHILE: f64 = 0.03;

#[derive(Clone, Debug, Serialize)]
pub struct Outcome {
    pub strategy: String,
    pub seed: u64,
    pub goods: i64,
    /// Cumulative goods after every tenth cycle.
    pub goods_by_decade: Vec<i64>,
    pub energy_used: i64,
    pub ore_drawn: i64,
    /// Energy spent on research, prototypes and tests, refuted ones included.
    pub development_energy: i64,
    pub designs_tested: usize,
    /// Per kind, the design in force at the end.
    pub standard: BTreeMap<String, String>,
    /// Highest generation built to an adopted design.
    pub improved_generation: i64,
    /// Mean ticks to build one machine.
    pub build_ticks: f64,
    /// Share of cycles ending with a working machine of every kind.
    pub coverage: f64,
    /// Nothing delivered during the last twentieth of the run.
    pub collapsed: bool,
    pub state_sha256: String,
}

/// What the recent journal says about where time and energy go.
#[derive(Default)]
struct Ledger {
    busy: BTreeMap<String, f64>,
    energy: BTreeMap<String, f64>,
    upkeep: BTreeMap<String, f64>,
    scarce: bool,
}

/// The world a tournament is held in.
pub struct Setting {
    pub world: fn(u64, bool) -> WorldSpec,
    /// Policy shared by all strategies before each adds its own.
    pub policy: fn() -> Policy,
    pub background: fn(u64, i64) -> Vec<Scheduled>,
    /// Kind to add when energy, not machine time, is short.
    pub power: &'static str,
}

pub const SHOP: Setting = Setting { world: evolving_shop, policy: shop_demand, background, power: "solar" };

fn shop_demand() -> Policy {
    let mut policy = strategy("kit-and-spares");
    // More demand than any strategy can meet, and stocks to work ahead.
    (policy.batches_per_cycle, policy.parallel) = (30, true);
    policy.buffers = [("ore", 24), ("steel", 24), ("part", 20), ("module", 3)].map(|(r, n)| (r.into(), n)).into();
    policy
}

struct Strategist {
    power: &'static str,
    name: String,
    rng: Rng,
    policy: Policy,
    started: i64,
}

impl Strategist {
    fn new(name: &str, seed: u64, setting: &Setting) -> Strategist {
        let mut policy = (setting.policy)();
        if name == "maintenance" {
            (policy.repair_pct, policy.renew_pct) = (60, 70);
            policy.fleet.values_mut().for_each(|n| *n += 1);
        }
        Strategist { power: setting.power, name: name.into(), rng: Rng(seed ^ 0x57A7), policy, started: 0 }
    }

    fn review(&self, world: &World, recent: &[Entry], ticks: i64) -> Ledger {
        let mut l = Ledger::default();
        let kind_of: BTreeMap<u64, &String> = world.state.assets.iter().map(|(id, a)| (*id, &a.kind)).collect();
        let (mut all_energy, mut all_time) = (1.0, 1.0);
        for e in recent {
            let (Command::Start { recipe, tools, .. } | Command::Research { recipe, tools, .. }) = &e.command else {
                continue;
            };
            let [Event::JobStarted { energy, .. }] = e.events[..] else { continue };
            let r = &world.spec.recipes[recipe];
            all_energy += energy as f64;
            for t in tools {
                all_time += r.duration as f64;
                if let Some(kind) = kind_of.get(t) {
                    *l.busy.entry(kind.to_string()).or_default() += r.duration as f64;
                    *l.energy.entry(kind.to_string()).or_default() += energy as f64;
                }
                if let Effect::Build { kind } | Effect::Repair { kind, .. } | Effect::Scrap { kind } = &r.effect {
                    *l.upkeep.entry(kind.clone()).or_default() += r.duration as f64;
                }
            }
        }
        for (kind, t) in &mut l.busy {
            let n = world.state.assets.values().filter(|a| a.kind == *kind).count().max(1);
            *t /= (ticks * n as i64) as f64;
        }
        l.energy.values_mut().for_each(|e| *e /= all_energy);
        l.upkeep.values_mut().for_each(|e| *e /= all_time);
        let site = &world.state.sites[&self.policy.site];
        l.scarce = site.energy * 4 < world.spec.sites[&self.policy.site].energy_store;
        l
    }

    /// Realised percent of the declared gain: measured, or the average of what
    /// was measured on this axis for other kinds, or a sceptical prior.
    fn belief(&self, world: &World, kind: &str, axis: &str) -> f64 {
        let mut similar = vec![];
        for d in world.state.designs.values() {
            let (Some(m), Some(level)) = (&d.measured, d.levels.get(axis)) else { continue };
            let spec = &world.spec.kinds[&d.kind];
            let declared = (spec.axes[axis].gain_pct * level) as f64;
            let real = match spec.axes[axis].effect {
                AxisEffect::Life => (m.life * 100 / spec.life - 100) as f64,
                AxisEffect::Speed => (m.speed_pct - 100) as f64,
                AxisEffect::Energy => (100 - m.energy_pct) as f64,
                AxisEffect::Generation => (m.generates * 100 / spec.generates.max(1) - 100) as f64,
            };
            if d.kind == kind {
                return real / declared;
            }
            similar.push(real / declared);
        }
        (similar.iter().sum::<f64>() + 0.6 * 2.0) / (similar.len() as f64 + 2.0)
    }

    /// Next design by expected relief of the current bottleneck.
    fn propose(&self, world: &World, l: &Ledger) -> Option<(String, Amounts)> {
        let mut best: Option<(f64, String, Amounts)> = None;
        for (kind, k) in &world.spec.kinds {
            let current =
                self.policy.standard.get(kind).map(|d| world.state.designs[d].levels.clone()).unwrap_or_default();
            for (axis, a) in &k.axes {
                let level = a.max_level;
                if current.get(axis) == Some(&level) {
                    continue;
                }
                let gain = self.belief(world, kind, axis) * (a.gain_pct * level) as f64 / 100.0;
                let share = |m: &BTreeMap<String, f64>| m.get(kind).copied().unwrap_or(0.0);
                let value = match a.effect {
                    AxisEffect::Life => share(&l.upkeep) * gain / (1.0 + gain.max(0.0)),
                    AxisEffect::Speed => share(&l.busy) * gain * if l.scarce { 0.3 } else { 1.0 },
                    AxisEffect::Energy => share(&l.energy) * gain * if l.scarce { 1.0 } else { 0.2 },
                    AxisEffect::Generation => gain * if l.scarce { 1.0 } else { 0.2 },
                };
                let mut levels = current.clone();
                levels.insert(axis.clone(), level);
                let known = world.state.designs.values().any(|d| d.kind == *kind && d.levels == levels);
                if !known && value > best.as_ref().map_or(WORTHWHILE, |b| b.0) {
                    best = Some((value, kind.clone(), levels));
                }
            }
        }
        best.map(|(_, kind, levels)| (kind, levels))
    }

    /// Once per cycle, before planning.
    fn think(&mut self, world: &World, recent: &[Entry], ticks: i64) {
        let cycle = world.state.tick / self.policy.cycle;
        let working =
            |k: &String| world.state.assets.values().any(|a| a.kind == *k && a.status == AssetStatus::Available);
        let healthy = world.spec.kinds.keys().all(working);
        if matches!(self.name.as_str(), "expansion" | "evolution") && healthy && cycle > 0 && cycle % 20 == 0 {
            let l = self.review(world, recent, ticks);
            let busiest = l.busy.iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|(k, _)| k.clone());
            let kind = if l.scarce { Some(self.power.to_string()) } else { busiest };
            // Room for four more of the largest kind must stay free.
            let space = |k: &String| world.spec.kinds[k].space;
            let floor: i64 = self.policy.fleet.iter().map(|(k, n)| n * space(k)).sum();
            let largest = world.spec.kinds.keys().map(space).max().unwrap_or(1);
            if floor + 4 * largest < world.spec.sites[&self.policy.site].space {
                if let Some(n) = kind.and_then(|k| self.policy.fleet.get_mut(&k)) {
                    *n += 1;
                }
            }
        }
        if self.name != "random-design" && self.name != "evolution" {
            return;
        }
        if let Some(p) = &self.policy.project {
            let done = world.state.designs.get(&p.name).filter(|d| d.status == DesignStatus::Validated);
            if let Some(d) = done {
                let measured = d.measured.as_ref().expect("validated");
                let k = &world.spec.kinds[&p.kind];
                let old = self.policy.standard.get(&p.kind).and_then(|d| world.state.designs[d].measured.clone());
                let old = old.unwrap_or_else(|| k.performance(&Amounts::new(), |_| 100));
                let relative = |new: i64, old: i64| (new - old) as f64 / old.max(1) as f64;
                let gain = relative(measured.life, old.life)
                    + relative(measured.speed_pct, old.speed_pct)
                    + relative(old.energy_pct, measured.energy_pct)
                    + relative(measured.generates, old.generates);
                // The random strategy trusts its design; evolution its test.
                if self.name == "random-design" || gain > 0.05 {
                    self.policy.standard.insert(p.kind.clone(), p.name.clone());
                }
                self.policy.project = None;
            } else if cycle - self.started > 60 && !world.state.designs.contains_key(&p.name) {
                self.policy.project = None; // could not even be started
            }
        }
        if self.policy.project.is_some() || !healthy || cycle < WINDOW {
            return;
        }
        let choice = if self.name == "evolution" {
            self.propose(world, &self.review(world, recent, ticks))
        } else {
            let kinds: Vec<&String> = world.spec.kinds.keys().collect();
            let kind = (*self.rng.pick(&kinds)).clone();
            let axes: Vec<_> = world.spec.kinds[&kind].axes.iter().map(|(a, x)| (a.clone(), x.max_level)).collect();
            let (axis, most) = self.rng.pick(&axes).clone();
            let levels: Amounts = [(axis, self.rng.range(1, most))].into();
            let known = world.state.designs.values().any(|d| d.kind == kind && d.levels == levels);
            (!known).then_some((kind, levels))
        };
        if let Some((kind, levels)) = choice {
            let name = format!("{kind}-{}", world.state.designs.len() + 1);
            let parent = self.policy.standard.get(&kind).cloned();
            self.policy.project = Some(Project { name, kind, levels, parent });
            self.started = cycle;
        }
    }
}

pub fn live(name: &str, seed: u64, crowded: bool, cycles: i64, out: Option<&Path>) -> Outcome {
    live_in(&SHOP, name, seed, crowded, cycles, out)
}

pub fn live_in(setting: &Setting, name: &str, seed: u64, crowded: bool, cycles: i64, out: Option<&Path>) -> Outcome {
    let mut spec = (setting.world)(seed, crowded);
    let mut s = Strategist::new(name, seed, setting);
    let (cycle, site) = (s.policy.cycle, s.policy.site.clone());
    spec.hidden.disturbances = (setting.background)(seed, cycles * cycle);
    let mut world = World::new(spec).expect("valid world");
    let mut entries: Vec<Entry> = vec![];
    let mut marks: Vec<usize> = vec![];
    let (mut covered, mut goods_by_decade) = (0, vec![]);
    let goods = |w: &World| w.state.sites[&site].exported.values().sum::<i64>();
    let mut late = 0;
    for c in 0..cycles {
        let back = marks.len().saturating_sub(WINDOW as usize);
        let recent = &entries[marks.get(back).copied().unwrap_or(0)..];
        s.think(&world, recent, ((marks.len() - back) as i64).max(1) * cycle);
        marks.push(entries.len());
        run(&mut world, &s.policy, 1, &mut entries, &mut |_| {});
        let has = |k: &String| world.state.assets.values().any(|a| a.kind == *k && a.status == AssetStatus::Available);
        covered += i64::from(world.spec.kinds.keys().all(has));
        if (c + 1) % 10 == 0 {
            goods_by_decade.push(goods(&world));
        }
        if c + 1 == cycles - cycles / 20 {
            late = goods(&world);
        }
    }
    let broken = crate::invariants::audit(&world);
    assert!(broken.is_empty(), "invariants violated: {broken:?}");
    let (mut development_energy, mut builds, mut build_ticks) = (0, 0, 0);
    let mut start = 0;
    for e in &entries {
        for x in &e.events {
            let Event::JobStarted { end, energy, .. } = x else { continue };
            match &e.command {
                Command::Research { .. } => development_energy += energy,
                Command::Start { recipe, design, .. } => match &world.spec.recipes[recipe].effect {
                    Effect::Validate { .. } => development_energy += energy,
                    Effect::Build { .. } => {
                        (builds, build_ticks) = (builds + 1, build_ticks + end - start);
                        let first = design.as_ref().is_some_and(|d| {
                            !entries[..e.seq as usize - 1]
                                .iter()
                                .any(|p| matches!(&p.command, Command::Start { design: Some(x), .. } if x == d))
                        });
                        development_energy += if first { *energy } else { 0 };
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        if let Command::Advance { to } = e.command {
            start = to;
        }
    }
    let shop = &world.state.sites[&site];
    let drawn = |(r, v): (&String, &crate::spec::ReserveSpec)| {
        v.amount + shop.regenerated.get(r).unwrap_or(&0) - shop.reserves[r]
    };
    let improved = world.state.assets.values().filter(|a| {
        a.design.is_some() && a.design.as_ref() == s.policy.standard.get(&a.kind) && a.status == AssetStatus::Available
    });
    let outcome = Outcome {
        strategy: name.into(),
        seed,
        goods: goods(&world),
        goods_by_decade,
        energy_used: shop.energy_ledger.used,
        ore_drawn: world.spec.sites[&site].reserves.iter().map(drawn).sum(),
        development_energy,
        designs_tested: world.state.designs.values().filter(|d| d.measured.is_some()).count(),
        standard: s.policy.standard.clone(),
        improved_generation: improved.map(|a| a.generation).max().unwrap_or(0),
        build_ticks: build_ticks as f64 / f64::from(builds.max(1)),
        coverage: covered as f64 / cycles as f64,
        collapsed: goods(&world) == late,
        state_sha256: world.state.digest(),
    };
    if let Some(dir) = out {
        export(&world, &entries, &dir.join(format!("{name}-{seed}"))).expect("evidence is writable");
    }
    outcome
}

pub fn tournament(seeds: &[u64], crowded: bool, cycles: i64, out: Option<&Path>) -> Vec<Outcome> {
    tournament_in(&SHOP, seeds, crowded, cycles, out)
}

pub fn tournament_in(setting: &Setting, seeds: &[u64], crowded: bool, cycles: i64, out: Option<&Path>) -> Vec<Outcome> {
    let tasks: Vec<(&str, u64)> = seeds.iter().flat_map(|s| STRATEGIES.map(|n| (n, *s))).collect();
    parallel(&tasks, |(name, seed)| live_in(setting, name, *seed, crowded, cycles, out))
}
