// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Minimum industrial seeds (Gate 2): which machines, materials, energy and
//! know-how must be brought to a site so that it can start up by itself?
//!
//! Every combination of the components on offer is decided on its own. A
//! relaxation without quantities or time may prove it hopeless; otherwise all
//! schedules are enumerated on the kernel itself, tick by tick. Nothing is
//! inferred from one seed about another: a larger seed is not always better,
//! because machines take up space. The independent counterpart is
//! `audit/iccr3/reference/seed_oracle.py`.

use crate::kernel::{AssetStatus, Command, Event, World};
use crate::spec::*;
use crate::worlds::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Part {
    Machine { kind: String, precision: i64 },
    Stock { resource: String, qty: i64 },
    Energy { amount: i64 },
    Knowledge { recipe: String },
}

/// Something that can be brought along, up to `most` times.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub part: Part,
    pub most: i64,
    pub cost: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedProblem {
    pub id: String,
    /// The bare site: environment, physics and what everybody knows.
    pub spec: WorldSpec,
    pub offer: Vec<Component>,
    /// Stock to be reached, and working machines to be *built there*.
    pub stock: Amounts,
    pub machines: Amounts,
    pub deadline: i64,
}

/// What is known about one seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Finding {
    /// Executed on the kernel.
    ExecutablyReachable,
    /// Not refuted by the relaxation, and the search stopped before deciding.
    StructurallyReachable,
    /// All schedules up to the deadline were tried.
    InfeasibleWithinBound,
    /// No schedule of any length can work.
    ProvenInfeasible,
}

/// What is known about the cheapest seed, by one measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Verdict {
    /// Works, and everything better was refuted.
    ProvenMinimal,
    /// Works, but something better is undecided.
    Feasible,
    InfeasibleWithinBound,
    ProvenInfeasible,
    /// Nothing found before the limit. Says nothing about feasibility.
    SearchLimit,
    /// Worked in the plan but not in reality.
    Unresolved,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    /// Copies of each component on offer.
    pub seed: Vec<i64>,
    pub finding: Finding,
    /// Earliest tick at which the goal can be reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub witness: Vec<Command>,
    pub states: usize,
}

pub const MEASURES: [&str; 6] = ["equipment", "mass_g", "energy", "cost", "dependencies", "time"];
const SITE: &str = "site";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Best {
    pub verdict: Verdict,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<Vec<i64>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Answer {
    pub id: String,
    pub rows: Vec<Row>,
    pub best: BTreeMap<String, Best>,
    /// Seeds that no other seed beats or equals in every measure.
    pub pareto: Vec<Vec<i64>>,
    /// Working seeds none of whose parts can be left out: alternative ways.
    pub irreducible: Vec<Vec<i64>>,
    /// Cheapest seed that still works after losing any one of its machines.
    pub tolerant: Best,
}

impl SeedProblem {
    /// Every combination on offer, in odometer order.
    pub fn seeds(&self) -> Vec<Vec<i64>> {
        self.offer.iter().fold(vec![vec![]], |all, c| {
            all.into_iter().flat_map(|s| (0..=c.most).map(move |n| [s.clone(), vec![n]].concat())).collect()
        })
    }

    pub fn world(&self, seed: &[i64]) -> WorldSpec {
        let mut spec = self.spec.clone();
        let site = spec.sites.get_mut(SITE).expect("the site");
        for (c, n) in self.offer.iter().zip(seed).filter(|(_, n)| **n > 0) {
            match &c.part {
                Part::Machine { kind, precision } => {
                    let machine = SeedAsset { kind: kind.clone(), precision: *precision };
                    site.assets.extend(std::iter::repeat_n(machine, *n as usize));
                }
                Part::Stock { resource, qty } => *site.inventory.entry(resource.clone()).or_default() += qty * n,
                Part::Energy { amount } => site.energy += amount * n,
                Part::Knowledge { recipe } => drop(site.authorized.insert(recipe.clone())),
            }
        }
        spec
    }

    /// The measures of a seed that do not depend on what is done with it.
    pub fn price(&self, seed: &[i64]) -> [i64; 5] {
        let mut p = [0; 5];
        for (c, n) in self.offer.iter().zip(seed).filter(|(_, n)| **n > 0) {
            match &c.part {
                Part::Machine { kind, .. } => {
                    p[0] += n;
                    p[1] += n * self.spec.kinds[kind].mass_g;
                }
                Part::Stock { resource, qty } => p[1] += n * qty * self.spec.resources[resource].mass_g,
                Part::Energy { amount } => p[2] += n * amount,
                Part::Knowledge { .. } => {}
            }
            p[3] += n * c.cost;
            p[4] += 1;
        }
        p
    }

    pub fn reached(&self, w: &World) -> bool {
        let working = |kind: &String| {
            let able =
                |a: &&crate::kernel::Asset| a.kind == *kind && a.generation > 0 && a.status == AssetStatus::Available;
            w.state.assets.values().filter(able).count() as i64
        };
        self.stock.iter().all(|(r, n)| w.state.stock(SITE, r, 0) >= *n)
            && self.machines.iter().all(|(k, n)| working(k) >= *n)
    }

    /// Could the goal be reached if nothing were ever used up?
    fn conceivable(&self, spec: &WorldSpec) -> bool {
        let site = &spec.sites[SITE];
        let mut goods: BTreeSet<&String> = site.inventory.iter().filter(|(_, n)| **n > 0).map(|(r, _)| r).collect();
        let able = |precision: i64, kind: &String, u: &Use| {
            precision >= u.min_precision && spec.kinds[kind].capabilities.contains(&u.capability)
        };
        let mut fleet: Vec<(i64, &String, bool)> = site.assets.iter().map(|a| (a.precision, &a.kind, false)).collect();
        let mut frames: BTreeSet<&String> = BTreeSet::new();
        loop {
            let before = (goods.len(), fleet.len(), frames.len());
            let power =
                site.energy > 0 || site.energy_inflow > 0 && fleet.iter().any(|(_, k, _)| spec.kinds[*k].generates > 0);
            for r in site.authorized.iter().map(|r| &spec.recipes[r]) {
                let ground = |x: &String| site.reserves.get(x).is_some_and(|v| v.amount > 0 || v.regen > 0);
                let possible = (r.energy == 0 || power)
                    && r.inputs.keys().all(|x| goods.contains(x))
                    && r.extracts.keys().all(ground)
                    && r.uses.iter().all(|u| fleet.iter().any(|(p, k, _)| able(*p, k, u)));
                if !possible {
                    continue;
                }
                goods.extend(r.outputs.keys());
                match &r.effect {
                    Effect::Build { kind } => drop(frames.insert(kind)),
                    Effect::Commission { kind }
                        if frames.contains(kind) && !fleet.contains(&(i64::MAX, kind, true)) =>
                    {
                        fleet.push((i64::MAX, kind, true))
                    }
                    _ => {}
                }
            }
            if before == (goods.len(), fleet.len(), frames.len()) {
                break;
            }
        }
        self.stock.iter().all(|(r, n)| *n == 0 || goods.contains(r))
            && self.machines.iter().all(|(k, n)| *n == 0 || fleet.iter().any(|(_, x, built)| *built && *x == k))
    }

    /// Exhaustive search needs worlds in which equal-looking states are equal.
    fn exact(&self) -> Result<(), String> {
        let plain = |r: &RecipeSpec| {
            r.yield_ppm == PPM
                && r.min_grade == 0
                && r.grade_delta == 0
                && !r.exports
                && r.uses.iter().all(|u| !u.sets_grade)
                && matches!(r.effect, Effect::Transform | Effect::Build { .. } | Effect::Commission { .. })
        };
        let simple = self.spec.sites.len() == 1
            && self.spec.sites.contains_key(SITE)
            && self.spec.sites[SITE].inventory_grade == 1000
            && self.spec.kinds.values().all(|k| k.slots == 1 && k.axes.is_empty() && k.provides.is_empty())
            && self.spec.recipes.values().all(plain);
        if simple {
            Ok(())
        } else {
            Err("the world has features the exhaustive search does not cover".into())
        }
    }

    pub fn decide(&self, seed: &[i64], limit: usize) -> Row {
        let row = |finding| Row { seed: seed.to_vec(), finding, time: None, witness: vec![], states: 0 };
        let spec = self.world(seed);
        // Machines that do not fit on the site cannot be delivered.
        let Ok(world) = World::new(spec) else { return row(Finding::ProvenInfeasible) };
        if !self.conceivable(&world.spec) {
            return row(Finding::ProvenInfeasible);
        }
        let (found, states) = self.search(world, limit);
        match found {
            Found::Schedule(witness, time) => {
                Row { time: Some(time), witness, states, ..row(Finding::ExecutablyReachable) }
            }
            Found::Nothing => Row { states, ..row(Finding::InfeasibleWithinBound) },
            Found::Limit => Row { states, ..row(Finding::StructurallyReachable) },
        }
    }

    /// Least time between the end of each recipe and a goal it contributes to,
    /// if nothing else were ever missing.
    fn lags(&self, spec: &WorldSpec, names: &[String]) -> BTreeMap<String, i64> {
        const NEVER: i64 = 1 << 30;
        let mut lag: BTreeMap<String, i64> = names.iter().map(|n| (n.clone(), NEVER)).collect();
        loop {
            // Shortest way from the start of some recipe that `wants` it.
            let via = |wants: &dyn Fn(&RecipeSpec) -> bool| {
                let users = names.iter().filter(|n| wants(&spec.recipes[*n]));
                users.map(|n| spec.recipes[n].duration + lag[n]).min().unwrap_or(NEVER)
            };
            let next: BTreeMap<String, i64> = names
                .iter()
                .map(|n| {
                    let r = &spec.recipes[n];
                    let goods = r.outputs.keys().map(|o| {
                        let wanted = self.stock.get(o).is_some_and(|n| *n > 0);
                        if wanted {
                            0
                        } else {
                            via(&|u| u.inputs.contains_key(o))
                        }
                    });
                    let machine = match &r.effect {
                        Effect::Build { kind } => {
                            via(&|u| matches!(&u.effect, Effect::Commission { kind: k } if k == kind))
                        }
                        Effect::Commission { kind } if self.machines.contains_key(kind) => 0,
                        Effect::Commission { kind } => {
                            let k = &spec.kinds[kind];
                            let serves = |u: &RecipeSpec| u.uses.iter().any(|x| k.capabilities.contains(&x.capability));
                            via(&|u| serves(u) || k.generates > 0 && u.energy > 0)
                        }
                        _ => NEVER,
                    };
                    (n.clone(), goods.chain([machine]).min().unwrap_or(NEVER).min(NEVER))
                })
                .collect();
            if next == lag {
                return lag;
            }
            lag = next;
        }
    }

    /// Breadth first over time: the first schedule found is a fastest one.
    pub fn search(&self, start: World, limit: usize) -> (Found, usize) {
        struct Node {
            world: World,
            parent: Option<usize>,
            command: Option<Command>,
            /// Starts within a tick commute, so only ordered ones are tried.
            next: usize,
        }
        let names: Vec<String> = start.spec.sites[SITE].authorized.iter().cloned().collect();
        let lag = self.lags(&start.spec, &names);
        let path = |nodes: &[Node], mut at: usize| {
            let mut commands = vec![];
            while let Some(parent) = nodes[at].parent {
                commands.extend(nodes[at].command.clone());
                at = parent;
            }
            commands.reverse();
            commands
        };
        if self.reached(&start) {
            return (Found::Schedule(vec![], start.state.tick), 1);
        }
        let mut seen: HashSet<Box<[i16]>> = HashSet::from([key(&start)]);
        let mut empty = start.clone();
        (empty.state.sites, empty.state.assets) = Default::default();
        let mut nodes = vec![Node { world: start, parent: None, command: None, next: 0 }];
        let mut layer = 0..1;
        while nodes[layer.start].world.state.tick < self.deadline {
            // All sets of jobs that can begin now; the layer grows meanwhile.
            let mut at = layer.start;
            while at < nodes.len() {
                for (i, recipe) in names.iter().enumerate().skip(nodes[at].next) {
                    let r = &nodes[at].world.spec.recipes[recipe];
                    // What comes too late to be of use can only do harm: without
                    // it, any schedule that works still works.
                    if nodes[at].world.state.tick + r.duration + lag[recipe] > self.deadline {
                        continue;
                    }
                    for command in starts(&nodes[at].world, recipe) {
                        let mut world = nodes[at].world.clone();
                        if world.apply(command.clone()).is_ok() && seen.insert(key(&world)) {
                            nodes.push(Node { world, parent: Some(at), command: Some(command), next: i });
                        }
                    }
                }
                at += 1;
                if nodes.len() > limit {
                    return (Found::Limit, nodes.len());
                }
            }
            let end = nodes.len();
            for at in layer.start..end {
                let mut world = nodes[at].world.clone();
                let command = Command::Advance { to: world.state.tick + 1 };
                world.apply(command.clone()).expect("time passes");
                if self.reached(&world) {
                    let time = world.state.tick;
                    let mut commands = path(&nodes, at);
                    commands.push(command);
                    return (Found::Schedule(merge(commands), time), nodes.len());
                }
                if seen.insert(key(&world)) {
                    nodes.push(Node { world, parent: Some(at), command: Some(command), next: 0 });
                }
            }
            if nodes.len() == end {
                break;
            }
            // Earlier worlds are never expanded again; free them.
            nodes[layer.start..end].iter_mut().for_each(|n| n.world = empty.clone());
            layer = end..nodes.len();
        }
        (Found::Nothing, nodes.len())
    }

    pub fn answer(&self, limit: usize) -> Result<Answer, String> {
        self.exact()?;
        let rows: Vec<Row> = self.seeds().iter().map(|s| self.decide(s, limit)).collect();
        let price = |row: &Row, m: usize| if m < 5 { self.price(&row.seed)[m] } else { row.time.unwrap_or(0) };
        let mut best = BTreeMap::new();
        for (m, name) in MEASURES.iter().enumerate() {
            best.insert(name.to_string(), choose(&rows, |r| r.finding, |r| price(r, m), m == 5));
        }
        let works: Vec<&Row> = rows.iter().filter(|r| r.finding == Finding::ExecutablyReachable).collect();
        let measures = |r: &Row| -> Vec<i64> { (0..6).map(|m| price(r, m)).collect() };
        let beaten = |r: &Row| {
            let mine = measures(r);
            works.iter().any(|o| {
                let other = measures(o);
                other != mine && other.iter().zip(&mine).all(|(a, b)| a <= b)
            })
        };
        let by_seed: BTreeMap<&Vec<i64>, Finding> = rows.iter().map(|r| (&r.seed, r.finding)).collect();
        let less = |seed: &[i64], i: usize| -> Finding {
            let mut s = seed.to_vec();
            s[i] -= 1;
            by_seed[&s]
        };
        let refuted = |f: Finding| matches!(f, Finding::InfeasibleWithinBound | Finding::ProvenInfeasible);
        let parts = |seed: &[i64]| -> Vec<usize> { (0..seed.len()).filter(|i| seed[*i] > 0).collect() };
        let irreducible = works.iter().filter(|r| parts(&r.seed).into_iter().all(|i| refuted(less(&r.seed, i))));
        // After the loss of any machine the weakest finding decides.
        let after_loss = |r: &Row| {
            let machines = parts(&r.seed).into_iter().filter(|i| matches!(self.offer[*i].part, Part::Machine { .. }));
            let all: Vec<Finding> = machines.map(|i| less(&r.seed, i)).chain([r.finding]).collect();
            let weakest = [Finding::ProvenInfeasible, Finding::InfeasibleWithinBound, Finding::StructurallyReachable];
            weakest.into_iter().find(|f| all.contains(f)).unwrap_or(Finding::ExecutablyReachable)
        };
        Ok(Answer {
            id: self.id.clone(),
            pareto: works.iter().filter(|r| !beaten(r)).map(|r| r.seed.clone()).collect(),
            irreducible: irreducible.map(|r| r.seed.clone()).collect(),
            tolerant: choose(&rows, after_loss, |r| price(r, 3), false),
            best,
            rows,
        })
    }
}

pub enum Found {
    /// Commands and the tick at which the goal is reached.
    Schedule(Vec<Command>, i64),
    Nothing,
    Limit,
}

/// Best row by `value`, ties to the first. `any`: an undecided row could still
/// win whatever its price, as with time, which is unknown until it is decided.
fn choose(rows: &[Row], finding: impl Fn(&Row) -> Finding, value: impl Fn(&Row) -> i64, any: bool) -> Best {
    let works = rows.iter().filter(|r| finding(r) == Finding::ExecutablyReachable).min_by_key(|r| value(r));
    let open: Vec<&Row> = rows.iter().filter(|r| finding(r) == Finding::StructurallyReachable).collect();
    if let Some(r) = works {
        let better = open.iter().any(|o| any || value(o) < value(r));
        let verdict = if better { Verdict::Feasible } else { Verdict::ProvenMinimal };
        return Best { verdict, value: Some(value(r)), seed: Some(r.seed.clone()) };
    }
    let verdict = if !open.is_empty() {
        Verdict::SearchLimit
    } else if rows.iter().all(|r| finding(r) == Finding::ProvenInfeasible) {
        Verdict::ProvenInfeasible
    } else {
        Verdict::InfeasibleWithinBound
    };
    Best { verdict, value: None, seed: None }
}

/// Consecutive waiting is one command.
fn merge(commands: Vec<Command>) -> Vec<Command> {
    let mut out: Vec<Command> = vec![];
    for c in commands {
        match (out.last_mut(), &c) {
            (Some(Command::Advance { to }), Command::Advance { to: later }) => *to = *later,
            _ => out.push(c),
        }
    }
    out
}

/// One command per way to start a recipe that is not a mere renaming.
fn starts(world: &World, recipe: &str) -> Vec<Command> {
    let (spec, s) = (&world.spec, &world.state);
    let r = &spec.recipes[recipe];
    let mut ways: Vec<Vec<u64>> = vec![vec![]];
    let mut alike = BTreeSet::new();
    let target_kind = r.effect.target_kind();
    let mut idle: Vec<(u64, &crate::kernel::Asset)> = vec![];
    for (id, a) in s.assets.iter().filter(|(id, _)| s.load(**id) == 0) {
        // One idle machine per use, plus the target, of each sort suffices.
        let sort = (&a.kind, a.status as u8, a.health, a.precision, a.generation.min(1));
        if (0..=r.uses.len()).any(|copy| alike.insert((copy, sort))) {
            idle.push((*id, a));
        }
    }
    for u in &r.uses {
        ways = ways
            .into_iter()
            .flat_map(|tools| {
                let fits = idle.iter().filter(|(id, a)| {
                    a.status == AssetStatus::Available
                        && a.precision >= u.min_precision
                        && spec.kinds[&a.kind].capabilities.contains(&u.capability)
                        && !tools.contains(id)
                });
                let more: Vec<Vec<u64>> = fits.map(|(id, _)| [tools.clone(), vec![*id]].concat()).collect();
                more
            })
            .collect();
    }
    let targets: Vec<Option<u64>> = match target_kind {
        None => vec![None],
        Some(k) => {
            let fits = idle.iter().filter(|(_, a)| a.kind == k && a.status == AssetStatus::Uncommissioned);
            fits.map(|(id, _)| Some(*id)).collect()
        }
    };
    let start = |tools: &Vec<u64>, target: Option<u64>| Command::Start {
        site: SITE.into(),
        recipe: recipe.into(),
        tools: tools.clone(),
        target,
        design: None,
    };
    ways.iter().flat_map(|w| targets.iter().map(|t| start(w, *t)).collect::<Vec<_>>()).collect()
}

/// Everything about a state that can matter later, free of identities. With
/// one slot per machine, every machine belongs to at most one job.
fn key(world: &World) -> Box<[i16]> {
    let (spec, s) = (&world.spec, &world.state);
    let site = &s.sites[SITE];
    let mut out = vec![s.tick, site.energy];
    for r in spec.resources.keys() {
        out.push(site.lots.get(r).map_or(0, |lots| lots.iter().map(|l| l.qty).sum()));
        out.push(site.reserves.get(r).copied().unwrap_or(0));
    }
    out.extend(spec.sites[SITE].budgets.keys().map(|m| site.spent.get(m).copied().unwrap_or(0)));
    let kinds: BTreeMap<&String, i64> = spec.kinds.keys().zip(0..).collect();
    let recipes: BTreeMap<&String, i64> = spec.recipes.keys().zip(0..).collect();
    let machine = |id: &u64| {
        let a = &s.assets[id];
        [kinds[&a.kind], a.status as i64, a.health, a.precision, a.generation.min(1)]
    };
    let mut busy = BTreeSet::new();
    let mut jobs: Vec<Vec<i64>> = vec![];
    for j in s.jobs.values() {
        let mut job = vec![recipes[&j.recipe], j.end];
        for id in j.tools.iter().chain(&j.target) {
            busy.insert(*id);
            job.extend(machine(id));
        }
        jobs.push(job);
    }
    jobs.sort();
    let mut idle: Vec<_> = s.assets.keys().filter(|id| !busy.contains(id)).map(machine).collect();
    idle.sort();
    out.push(jobs.len() as i64);
    out.extend(jobs.into_iter().flat_map(|j| [vec![j.len() as i64], j].concat()));
    out.extend(idle.into_iter().flatten());
    out.into_iter().map(|n| i16::try_from(n).expect("a small workshop")).collect()
}

/// One attempt to start up in a world that may hold surprises.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trial {
    pub problem: String,
    pub seed: Vec<i64>,
    pub tolerant: bool,
    pub spec: WorldSpec,
    pub finding: Option<Verdict>,
    pub time: Option<i64>,
    pub replans: usize,
    pub commands: Vec<Command>,
}

/// Follow the plan until something unannounced happens, then plan again.
pub fn attempt(
    p: &SeedProblem,
    seed: &[i64],
    tolerant: bool,
    surprise: Scheduled,
    limit: usize,
) -> Result<Trial, String> {
    let mut spec = p.world(seed);
    spec.hidden.disturbances = vec![surprise];
    let public = Arc::new(spec.public());
    let mut real = World::new(spec.clone())?;
    let mut trial = Trial {
        problem: p.id.clone(),
        seed: seed.to_vec(),
        tolerant,
        spec,
        finding: None,
        time: None,
        replans: 0,
        commands: vec![],
    };
    loop {
        // The future is not in the world the planner is given.
        let view = World { spec: public.clone(), ..real.clone() };
        let plan = match p.search(view, limit).0 {
            Found::Schedule(plan, _) => plan,
            Found::Nothing => {
                trial.finding = Some(Verdict::Unresolved);
                return Ok(trial);
            }
            Found::Limit => {
                trial.finding = Some(Verdict::SearchLimit);
                return Ok(trial);
            }
        };
        let mut surprised = false;
        'plan: for command in plan {
            let steps: Vec<Command> = match command {
                Command::Advance { to } => (real.state.tick + 1..=to).map(|to| Command::Advance { to }).collect(),
                other => vec![other],
            };
            for step in steps {
                let entry = real.apply(step.clone())?;
                trial.commands.push(step);
                if entry.events.iter().any(|e| matches!(e, Event::Disturbed { .. })) {
                    surprised = true;
                    break 'plan;
                }
            }
        }
        if p.reached(&real) {
            trial.commands = merge(trial.commands);
            trial.finding = Some(Verdict::Feasible);
            trial.time = Some(real.state.tick);
            return Ok(trial);
        }
        if !surprised {
            return Err(format!("{}: the plan was followed and failed", p.id));
        }
        trial.replans += 1;
    }
}

/// The cheapest and the cheapest tolerant seed of a problem, each losing each
/// of its machines in turn, at the same relative moment.
pub fn trials(p: &SeedProblem, answer: &Answer, seed: u64, limit: usize) -> Result<Vec<Trial>, String> {
    let (Some(cheap), Some(safe)) = (answer.best["cost"].seed.clone(), answer.tolerant.seed.clone()) else {
        return Ok(vec![]);
    };
    let mut rng = Rng(seed ^ 0x5EED);
    let share = rng.range(0, 99);
    let mut out = vec![];
    for (s, tolerant) in [(&cheap, false), (&safe, true)] {
        let time = answer.rows.iter().find(|r| r.seed == *s).and_then(|r| r.time).expect("it works");
        for (c, _) in p.offer.iter().zip(s).filter(|(_, n)| **n > 0) {
            let Part::Machine { kind, .. } = &c.part else { continue };
            let what = Disturbance::AssetDestruction { kind: kind.clone(), count: 1, max_generation: None };
            let surprise = Scheduled { tick: 1 + time * share / 100, site: SITE.into(), what };
            out.push(attempt(p, s, tolerant, surprise, limit)?);
        }
    }
    Ok(out)
}

fn list(items: &[(&str, i64)]) -> Amounts {
    items.iter().filter(|(_, n)| *n > 0).map(|(r, n)| (r.to_string(), *n)).collect()
}

/// A small random workshop to be started from nothing. Whether that is
/// possible is not known here.
pub fn problem(seed: u64) -> SeedProblem {
    let mut rng = Rng(seed.wrapping_mul(0x9E6C_63D0_876A_68E5));
    let r = &mut rng;
    let resources = [("ore", 2), ("metal", 1), ("part", 1), ("tool", 2), ("product", 3)];
    let mass = |a: &Amounts| -> i64 { a.iter().map(|(x, n)| resources.iter().find(|y| y.0 == x).unwrap().1 * n).sum() };
    let lathe_forms = r.range(0, 2) == 0;
    let bills: BTreeMap<&str, Amounts> = [
        ("furnace", list(&[("metal", r.range(1, 3))])),
        ("lathe", list(&[("metal", r.range(1, 2)), ("part", r.range(0, 1))])),
        ("press", list(&[("metal", 1), ("part", r.range(1, 2))])),
        ("solar", list(&[("part", r.range(1, 2))])),
    ]
    .into();
    let mut kinds = BTreeMap::new();
    for (k, bill) in &bills {
        let mut capabilities: BTreeSet<String> = match *k {
            "furnace" => ["heat".to_string()].into(),
            "lathe" => ["cut".to_string()].into(),
            "press" => ["form".to_string()].into(),
            _ => BTreeSet::new(),
        };
        if *k == "lathe" && lathe_forms {
            capabilities.insert("form".into());
        }
        let spec = KindSpec {
            mass_g: mass(bill),
            space: 1,
            slots: 1,
            life: r.range(2, 9),
            fatigue: 1,
            ageing: r.range(0, 1),
            capabilities,
            generates: if *k == "solar" { r.range(2, 5) } else { 0 },
            stores: 0,
            haul_g: 0,
            axes: BTreeMap::new(),
            provides: Amounts::new(),
        };
        kinds.insert(k.to_string(), spec);
    }
    let mut recipes = BTreeMap::new();
    let mut add = |r: &mut Rng, name: &str, effect: Effect, inputs: Amounts, outputs: Amounts, uses: &[&str]| {
        let built = if let Effect::Build { kind } = &effect { kinds[kind].mass_g } else { 0 };
        let dug = list(&[("ore", if name == "mine" { 2 } else { 0 })]);
        let waste_g = mass(&inputs) + mass(&dug) - mass(&outputs) - built;
        let using = |r: &mut Rng, c: &str| Use {
            capability: c.into(),
            min_precision: if r.range(0, 3) == 0 { 600 } else { 0 },
            wear: r.range(1, 2),
            sets_grade: false,
        };
        let recipe = RecipeSpec {
            effect,
            inputs,
            min_grade: 0,
            extracts: dug,
            outputs,
            exports: false,
            waste_g,
            uses: uses.iter().map(|c| using(r, c)).collect(),
            energy: r.range(0, 6),
            releases: 0,
            duration: r.range(1, 2),
            yield_ppm: PPM,
            grade_delta: 0,
            max_grade: 1000,
            occupies: if name == "mine" {
                list(&[("shaft", 1)])
            } else if r.range(0, 3) == 0 {
                list(&[("grid", 1)])
            } else {
                Amounts::new()
            },
        };
        recipes.insert(name.to_string(), recipe);
    };
    let n = r.range(1, 2);
    add(r, "mine", Effect::Transform, Amounts::new(), list(&[("ore", 2)]), &[]);
    add(r, "smelt", Effect::Transform, list(&[("ore", n)]), list(&[("metal", n)]), &["heat"]);
    add(r, "cut-part", Effect::Transform, list(&[("metal", 2)]), list(&[("part", 1)]), &["cut"]);
    add(r, "form-part", Effect::Transform, list(&[("metal", 1)]), list(&[("part", 1)]), &["form"]);
    let craft = *r.pick(&["cut", "form"]);
    let (m, p) = (r.range(1, 2), r.range(1, 2));
    add(r, "assemble", Effect::Transform, list(&[("metal", m), ("part", p + 1)]), list(&[("product", 1)]), &[craft]);
    for (k, bill) in &bills {
        let uses: Vec<&str> = [vec![*r.pick(&["cut", "form"])], vec![]][usize::from(r.range(0, 3) == 0)].clone();
        add(r, &format!("build-{k}"), Effect::Build { kind: k.to_string() }, bill.clone(), Amounts::new(), &uses);
        add(
            r,
            &format!("commission-{k}"),
            Effect::Commission { kind: k.to_string() },
            Amounts::new(),
            Amounts::new(),
            &[],
        );
    }
    let ore = r.range(0, 10);
    // Some know-how is not common, and some nobody can bring.
    let lost = if r.range(0, 9) == 0 { *r.pick(&["assemble", "mine"]) } else { "" };
    let secret: BTreeSet<String> =
        (0..r.range(0, 2)).map(|_| r.pick(&["form-part", "build-lathe", "build-press", "smelt"]).to_string()).collect();
    let site = SiteSpec {
        space: r.range(3, 6),
        energy: r.range(0, 6),
        energy_store: 60,
        energy_inflow: r.range(2, 6),
        reserves: [("ore".to_string(), ReserveSpec { amount: ore, capacity: 12, regen: r.range(0, 1) })].into(),
        inventory: list(&[("metal", r.range(0, 1))]),
        inventory_grade: 1000,
        assets: vec![],
        authorized: recipes.keys().filter(|n| !secret.contains(*n) && *n != lost).cloned().collect(),
        infrastructure: list(&[("grid", r.range(0, 2)), ("shaft", 1)]),
        budgets: BTreeMap::new(),
    };
    let mut site = site;
    if r.range(0, 4) == 0 {
        site.budgets.insert("energy".into(), BudgetSpec { limit: r.range(10, 40), period: *r.pick(&[0, 8]) });
    }
    let machine = |r: &mut Rng, kind: &str, precision: i64| Component {
        part: Part::Machine { kind: kind.into(), precision },
        most: r.range(1, 2),
        cost: r.range(3, 9) * precision / 200,
    };
    let mut offer = vec![machine(r, "furnace", 800), machine(r, "lathe", 800)];
    let fine = *r.pick(&[400, 800]);
    offer.push(machine(r, "press", fine));
    offer.last_mut().expect("just added").most = 1;
    let (qty, amount) = (r.range(2, 4), r.range(6, 20));
    offer.push(Component { part: Part::Stock { resource: "metal".into(), qty }, most: 1, cost: r.range(1, 6) });
    offer.push(Component { part: Part::Energy { amount }, most: r.range(1, 2), cost: r.range(1, 6) });
    for recipe in secret.into_iter().take(1) {
        offer.push(Component { part: Part::Knowledge { recipe }, most: 1, cost: r.range(2, 8) });
    }
    let product = r.range(0, 1);
    let machines = if product == 0 || r.range(0, 1) == 0 {
        [(r.pick(&["furnace", "lathe", "press", "solar"]).to_string(), 1)].into()
    } else {
        Amounts::new()
    };
    let spec = WorldSpec {
        schema: SCHEMA.into(),
        name: format!("seed-{seed}"),
        epoch: r.range(6, 12),
        resources: resources
            .map(|(n, m)| (n.to_string(), ResourceSpec { unit: "u".into(), mass_g: m, energy: 0 }))
            .into(),
        kinds,
        recipes,
        sites: [(SITE.to_string(), site)].into(),
        links: vec![],
        hidden: Hidden::default(),
    };
    let deadline = r.range(5, 9);
    SeedProblem { id: format!("{seed}"), spec, offer, stock: list(&[("product", product)]), machines, deadline }
}
