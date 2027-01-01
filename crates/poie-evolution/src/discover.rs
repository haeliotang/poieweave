// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Production pathway discovery (Gate 5).
//!
//! Best-first search backwards from the goal. A node is a multiset of steps;
//! expanding it repairs its first unmet requirement: a missing material, a
//! missing capability, too little energy, or an overloaded machine. A node with
//! no unmet requirement is scheduled on a copy of the *public* world, and only
//! a schedule that works there is tried on the real one. When reality differs
//! from the plan (a design measures worse than declared) the rest is replanned
//! from what was observed. This is combinatorial search over declared
//! primitives; it cannot discover a physical law.

use crate::goals::{Goal, Problem};
use crate::kernel::{AssetStatus, Command, Consignment, DesignStatus, Entry, Event, World};
use crate::spec::{Amounts, AxisEffect, Effect, Performance, RecipeSpec, Use, WorldSpec};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

const NODES: usize = 20_000;
const SIMULATIONS: usize = 400;
/// Nodes spent looking for something cheaper after a first success.
const POLISH: usize = 300;
const REPLANS: usize = 8;

type Place = (String, String);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Run {
        site: String,
        recipe: String,
    },
    /// Obtain one more commissioned machine, by building it or by finishing
    /// the uncommissioned asset `from`.
    Equip {
        site: String,
        kind: String,
        levels: Amounts,
        from: Option<u64>,
    },
    Haul {
        from: String,
        to: String,
        resource: String,
        qty: i64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Need {
    Material(Place, i64),
    Capability(String, String),
    Energy(String),
    Time(String, String),
    Space,
}

impl Need {
    fn name(&self) -> &'static str {
        match self {
            Need::Material(..) => "material",
            Need::Capability(..) => "capability",
            Need::Energy(_) => "energy",
            Need::Time(..) => "time",
            Need::Space => "space",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Node {
    steps: Vec<Step>,
    /// Extra stock found necessary when a schedule got stuck.
    extra: BTreeMap<Place, i64>,
}

struct Machine {
    site: String,
    kind: String,
    performance: Performance,
    precision: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Effort {
    pub nodes: usize,
    pub simulations: usize,
    /// Why schedules failed or partial plans had to be extended.
    pub obstacles: BTreeMap<String, usize>,
}

struct Search<'a> {
    world: &'a World,
    goal: &'a Goal,
    stock: BTreeMap<Place, i64>,
    machines: Vec<Machine>,
    unit: BTreeMap<Place, i64>,
    effort: &'a mut Effort,
}

struct Plan {
    entries: Vec<Entry>,
    energy: i64,
}

fn place(site: &str, resource: &str) -> Place {
    (site.into(), resource.into())
}

/// Reserves are accounted like stock that nothing can replenish.
fn ground(site: &str, resource: &str) -> Place {
    (site.into(), format!("~{resource}"))
}

impl Search<'_> {
    fn spec(&self) -> &WorldSpec {
        &self.world.spec
    }

    fn allowed(&self, site: &str) -> impl Iterator<Item = (&String, &RecipeSpec)> {
        self.spec().sites[site].authorized.iter().map(|id| (id, &self.spec().recipes[id]))
    }

    fn recipe(&self, site: &str, is: impl Fn(&Effect) -> bool) -> Option<(&String, &RecipeSpec)> {
        self.allowed(site).find(|(_, r)| is(&r.effect))
    }

    fn nominal(&self, kind: &str, levels: &Amounts) -> Performance {
        let spec = self.spec();
        spec.kinds[kind]
            .performance(levels, |axis| *spec.hidden.truth_pct.get(&format!("{kind}/{axis}")).unwrap_or(&100))
    }

    /// Recipes a step runs, in order. `None` if one of them is not authorized.
    fn stages(&self, step: &Step) -> Option<Vec<(&String, &RecipeSpec)>> {
        match step {
            Step::Run { recipe, .. } => self.spec().recipes.get_key_value(recipe).map(|r| vec![r]),
            Step::Haul { .. } => Some(vec![]),
            Step::Equip { site, kind, levels, from } => {
                let mut stages = vec![];
                let known = self.world.state.designs.values().find(|d| d.kind == *kind && d.levels == *levels);
                if from.is_none() {
                    if !levels.is_empty() && known.is_none() {
                        stages.push(self.recipe(site, |e| matches!(e, Effect::Research { kind: k } if k == kind))?);
                    }
                    stages.push(self.recipe(site, |e| matches!(e, Effect::Build { kind: k } if k == kind))?);
                }
                if !levels.is_empty() && known.is_none_or(|d| d.status != DesignStatus::Validated) {
                    stages.push(self.recipe(site, |e| matches!(e, Effect::Validate { kind: k } if k == kind))?);
                }
                stages.push(self.recipe(site, |e| matches!(e, Effect::Commission { kind: k } if k == kind))?);
                Some(stages)
            }
        }
    }

    fn site_of(step: &Step) -> &str {
        match step {
            Step::Run { site, .. } | Step::Equip { site, .. } => site,
            Step::Haul { from, .. } => from,
        }
    }

    /// Requirements of a node in repair order, and its energy.
    fn assess(&self, node: &Node) -> (Vec<Need>, i64) {
        let spec = self.spec();
        let mut balance = self.stock.clone();
        *balance.entry(place(&self.goal.site, &self.goal.resource)).or_default() -= self.goal.qty;
        for (p, n) in &node.extra {
            *balance.entry(p.clone()).or_default() -= n;
        }
        // (speed, energy, precision) of every machine slot, per site and capability.
        type Slots = Vec<(i64, i64, i64)>;
        let mut offers: BTreeMap<(&str, &str), Slots> = BTreeMap::new();
        let mut offer = |site, kind: &str, p: &Performance, precision| {
            let k = &spec.kinds.get_key_value(kind).expect("known kind").1;
            for c in &k.capabilities {
                for _ in 0..k.slots {
                    offers.entry((site, c)).or_default().push((p.speed_pct, p.energy_pct, precision));
                }
            }
        };
        for m in &self.machines {
            offer(&m.site, &m.kind, &m.performance, m.precision);
        }
        for step in &node.steps {
            if let Step::Equip { site, kind, levels, .. } = step {
                offer(site, kind, &self.nominal(kind, levels), i64::MAX);
            }
        }
        let mut lacking = BTreeSet::new();
        let mut load: BTreeMap<(&str, &str), i64> = BTreeMap::new();
        let mut spent: BTreeMap<&str, i64> = BTreeMap::new();
        for step in &node.steps {
            let site = Self::site_of(step);
            if let Step::Haul { from, to, resource, qty } = step {
                *balance.entry(place(from, resource)).or_default() -= qty;
                *balance.entry(place(to, resource)).or_default() += qty;
                let link = spec.links.iter().find(|l| l.from == *from && l.to == *to).expect("chosen link");
                let cargo = spec.resources[resource].mass_g * qty;
                *spent.entry(site).or_default() += (cargo + 999) / 1000 * link.energy_per_kg;
                continue;
            }
            for (_, r) in self.stages(step).expect("checked when added") {
                for (i, n) in &r.inputs {
                    *balance.entry(place(site, i)).or_default() -= n;
                }
                for (i, n) in &r.extracts {
                    *balance.entry(ground(site, i)).or_default() -= n;
                }
                for (o, n) in r.outputs.iter().filter(|_| !r.exports) {
                    *balance.entry(place(site, o)).or_default() += n;
                }
                let mut intensity = 100;
                for (i, u) in r.uses.iter().enumerate() {
                    let fit: Vec<_> = offers
                        .get(&(site, u.capability.as_str()))
                        .into_iter()
                        .flatten()
                        .filter(|o| o.2 >= u.min_precision)
                        .collect();
                    let Some(speed) = fit.iter().map(|o| o.0).max() else {
                        lacking.insert(Need::Capability(site.into(), u.capability.clone()));
                        continue;
                    };
                    let thrift = fit.iter().map(|o| o.1).min().expect("not empty");
                    intensity = if i == 0 { thrift } else { intensity.max(thrift) };
                    *load.entry((site, &u.capability)).or_default() += (r.duration * 100 + speed - 1) / speed;
                }
                *spent.entry(site).or_default() += r.energy * intensity / 100;
            }
            if let Step::Equip { site, kind, levels, from: None } = step {
                for (i, n) in spec.added_inputs(kind, levels) {
                    *balance.entry(place(site, &i)).or_default() -= n;
                }
                let extra: i64 = levels.iter().map(|(a, l)| spec.kinds[kind].axes[a].added_energy * l).sum();
                *spent.entry(site).or_default() += extra;
            }
        }
        let mut needs: Vec<Need> =
            balance.into_iter().filter(|(_, n)| *n < 0).map(|(p, n)| Need::Material(p, -n)).collect();
        needs.extend(lacking);
        let left = (self.goal.deadline - self.world.state.tick).max(0);
        for (site, used) in &spent {
            if *used > self.world.state.sites[*site].energy + self.supply(site, node) * left {
                needs.push(Need::Energy(site.to_string()));
            }
        }
        let mut late: Vec<_> =
            load.iter().map(|(k, n)| (n * 100 / offers[k].len() as i64, *k)).filter(|(n, _)| *n > left * 100).collect();
        late.sort_by_key(|(n, k)| (Reverse(*n), *k));
        needs.extend(late.into_iter().map(|(_, (s, c))| Need::Time(s.into(), c.into())));
        (needs, spent.values().sum())
    }

    fn supply(&self, site: &str, node: &Node) -> i64 {
        let running = self.machines.iter().filter(|m| m.site == site).map(|m| m.performance.generates);
        let planned = node.steps.iter().filter_map(|s| match s {
            Step::Equip { site: at, kind, levels, .. } if at == site => Some(self.nominal(kind, levels).generates),
            _ => None,
        });
        running.chain(planned).sum::<i64>().min(self.spec().sites[site].energy_inflow)
    }

    /// Capabilities ordered by how close they are to being the bottleneck.
    fn busiest(&self, node: &Node) -> Vec<(String, String)> {
        let mut load: BTreeMap<(String, String), i64> = BTreeMap::new();
        for step in &node.steps {
            for (_, r) in self.stages(step).expect("checked when added") {
                for u in &r.uses {
                    *load.entry((Self::site_of(step).into(), u.capability.clone())).or_default() += r.duration;
                }
            }
        }
        let mut order: Vec<_> = load.into_iter().collect();
        order.sort_by_key(|(k, n)| (Reverse(*n), k.clone()));
        order.into_iter().map(|(k, _)| k).collect()
    }

    /// All ways to add a machine for which `useful` holds.
    fn equip(&self, node: &Node, site: &str, useful: impl Fn(&str, &Amounts) -> bool) -> Vec<Step> {
        let mut steps = vec![];
        for (id, a) in &self.world.state.assets {
            let taken = node.steps.iter().any(|s| matches!(s, Step::Equip { from: Some(x), .. } if x == id));
            if a.site == site && a.status == AssetStatus::Uncommissioned && self.world.state.load(*id) == 0 && !taken {
                let levels = a.design.as_ref().map_or(Amounts::new(), |d| self.world.state.designs[d].levels.clone());
                if useful(&a.kind, &levels) {
                    steps.push(Step::Equip { site: site.into(), kind: a.kind.clone(), levels, from: Some(*id) });
                }
            }
        }
        for (kind, k) in &self.spec().kinds {
            let mut designs = vec![Amounts::new()];
            for (axis, a) in &k.axes {
                for base in designs.clone() {
                    for level in 1..=a.max_level {
                        let mut more = base.clone();
                        more.insert(axis.clone(), level);
                        designs.push(more);
                    }
                }
            }
            for levels in designs.into_iter().filter(|l| useful(kind, l)) {
                steps.push(Step::Equip { site: site.into(), kind: kind.clone(), levels, from: None });
            }
        }
        steps.retain(|s| self.stages(s).is_some());
        steps
    }

    /// Every single step that helps with a need.
    fn remedies(&self, node: &Node, need: &Need) -> Vec<Step> {
        let spec = self.spec();
        match need {
            Need::Material((site, resource), n) => {
                let mut steps: Vec<Step> = self
                    .allowed(site)
                    .filter(|(_, r)| matches!(r.effect, Effect::Transform) && !r.exports)
                    .filter(|(_, r)| r.outputs.contains_key(resource))
                    .map(|(id, _)| Step::Run { site: site.clone(), recipe: id.clone() })
                    .collect();
                for l in spec.links.iter().filter(|l| l.to == *site) {
                    let vehicles = self.machines.iter().filter(|m| m.site == l.from);
                    let haul = vehicles.map(|m| spec.kinds[&m.kind].haul_g).max().unwrap_or(0);
                    let Some(mass) = spec.resources.get(resource).map(|r| r.mass_g.max(1)) else { continue };
                    let back =
                        |s: &Step| matches!(s, Step::Haul { from, resource: x, .. } if from == site && x == resource);
                    if haul >= mass && !node.steps.iter().any(back) {
                        let (from, to, resource) = (l.from.clone(), site.clone(), resource.clone());
                        steps.push(Step::Haul { from, to, resource, qty: (*n).min(haul / mass) });
                    }
                }
                steps
            }
            Need::Capability(site, c) => {
                self.equip(node, site, |k, l| l.is_empty() && spec.kinds[k].capabilities.contains(c))
            }
            Need::Energy(site) => self.equip(node, site, |k, l| {
                let used = |c: &String| {
                    node.steps.iter().filter(|s| Self::site_of(s) == site).any(|s| {
                        let stages = self.stages(s).expect("checked when added");
                        stages.iter().any(|(_, r)| r.uses.iter().any(|u: &Use| u.capability == *c))
                    })
                };
                let better = self.nominal(k, l);
                let twin = node
                    .steps
                    .iter()
                    .any(|s| matches!(s, Step::Equip { kind, levels, .. } if kind == k && levels == l));
                !twin
                    && (better.generates > 0 || better.energy_pct < 100 && spec.kinds[k].capabilities.iter().any(used))
            }),
            Need::Time(site, c) => self.equip(node, site, |k, l| {
                let neutral = |a: &String| spec.kinds[k].axes[a].effect != AxisEffect::Speed;
                spec.kinds[k].capabilities.contains(c) && (l.is_empty() || !l.keys().all(neutral))
            }),
            Need::Space => vec![],
        }
    }

    /// Unit energy of every material, ignoring stock: the search heuristic.
    fn price(&mut self) {
        loop {
            let mut changed = false;
            let mut offers: Vec<(Place, i64)> = vec![];
            for (site, s) in &self.spec().sites {
                for (_, r) in self.allowed(site).filter(|(_, r)| matches!(r.effect, Effect::Transform) && !r.exports) {
                    let inputs = r.inputs.iter().map(|(i, n)| {
                        let stocked = self.stock.get(&place(site, i)).is_some_and(|have| have >= n);
                        self.unit.get(&place(site, i)).copied().or(stocked.then_some(0)).map(|c| c * n)
                    });
                    let mined = r.extracts.iter().all(|(i, n)| {
                        let regrows = s.reserves.get(i).is_some_and(|v| v.regen > 0);
                        regrows || self.stock.get(&ground(site, i)).is_some_and(|have| have >= n)
                    });
                    if let Some(sum) = inputs.sum::<Option<i64>>().filter(|_| mined) {
                        offers.extend(r.outputs.iter().map(|(o, n)| (place(site, o), (sum + r.energy + 1) / n + 1)));
                    }
                }
                for l in self.spec().links.iter().filter(|l| l.to == *site) {
                    for r in self.spec().resources.keys() {
                        let from = place(&l.from, r);
                        let stocked = self.stock.get(&from).is_some_and(|n| *n > 0).then_some(0);
                        if let Some(c) = self.unit.get(&from).copied().or(stocked) {
                            offers.push((place(site, r), c + l.energy_per_kg + 1));
                        }
                    }
                }
            }
            for (p, cost) in offers {
                if self.unit.get(&p).is_none_or(|c| cost < *c) {
                    self.unit.insert(p, cost);
                    changed = true;
                }
            }
            if !changed {
                return;
            }
        }
    }

    /// `None` when some missing material cannot be made at all.
    fn estimate(&self, needs: &[Need], energy: i64, steps: usize) -> Option<i64> {
        needs.iter().try_fold(energy + steps as i64, |sum, n| match n {
            Need::Material(p, n) => Some(sum + n * self.unit.get(p)?),
            _ => Some(sum),
        })
    }

    fn plan(&mut self) -> Option<Plan> {
        self.price();
        let root = Node { steps: vec![], extra: BTreeMap::new() };
        let mut heap = BinaryHeap::from([Reverse((0, root.clone()))]);
        let mut seen = BTreeSet::from([root]);
        let mut best: Option<Plan> = None;
        let (mut nodes, mut simulations, mut stop) = (0, 0, NODES);
        while let Some(Reverse((_, node))) = heap.pop() {
            nodes += 1;
            if nodes > stop || simulations >= SIMULATIONS {
                break;
            }
            let (needs, _) = self.assess(&node);
            let mut open: Vec<Need> = needs.into_iter().take(1).collect();
            if open.is_empty() {
                let mut reasons = vec![];
                for patient in [true, false] {
                    simulations += 1;
                    match self.simulate(&node, patient) {
                        Ok(plan) => {
                            if best.is_none() {
                                stop = nodes + POLISH;
                            }
                            if best.as_ref().is_none_or(|b| plan.energy < b.energy) {
                                best = Some(plan);
                            }
                            reasons.clear();
                            break;
                        }
                        Err(why) => reasons.push(why),
                    }
                }
                open = reasons;
            }
            open.sort();
            open.dedup();
            for need in open {
                *self.effort.obstacles.entry(need.name().into()).or_default() += 1;
                let mut children: Vec<Node> = vec![];
                // A schedule that was late may be helped at any busy machine.
                let spots = match &need {
                    Need::Time(s, c) if c.is_empty() => {
                        self.busiest(&node).into_iter().take(3).map(|(s, c)| Need::Time(s, c)).collect()
                    }
                    Need::Time(s, c) => vec![Need::Time(s.clone(), c.clone())],
                    Need::Material(p, n) if !p.1.starts_with('~') && self.assess(&node).0.is_empty() => {
                        let mut more = node.clone();
                        *more.extra.entry(p.clone()).or_default() += n;
                        children.push(more);
                        vec![]
                    }
                    other => vec![other.clone()],
                };
                for step in spots.iter().flat_map(|n| self.remedies(&node, n)) {
                    let mut child = node.clone();
                    child.steps.push(step);
                    child.steps.sort();
                    children.push(child);
                }
                for child in children {
                    let equips = child.steps.iter().filter(|s| matches!(s, Step::Equip { .. })).count();
                    if equips > 3 || child.steps.len() > 60 || seen.contains(&child) {
                        continue;
                    }
                    let (needs, energy) = self.assess(&child);
                    if let Some(f) = self.estimate(&needs, energy, child.steps.len()) {
                        seen.insert(child.clone());
                        heap.push(Reverse((f, child)));
                    }
                }
            }
        }
        self.effort.nodes += nodes;
        self.effort.simulations += simulations;
        best
    }

    /// Greedy list scheduling on a copy of the public world. In `patient` mode
    /// ordinary work waits for a better machine that is on its way.
    fn simulate(&self, node: &Node, patient: bool) -> Result<Plan, Need> {
        let mut world = self.world.clone();
        let mut entries: Vec<Entry> = vec![];
        let mut energy = 0;
        let mut tasks: Vec<Task> = node
            .steps
            .iter()
            .map(|step| Task {
                stages: self.stages(step).expect("checked when added").into_iter().map(|(id, _)| id.clone()).collect(),
                asset: if let Step::Equip { from, .. } = step { *from } else { None },
                job: None,
                step: step.clone(),
            })
            .collect();
        // Machines first, then whatever lies furthest upstream.
        let depth = |t: &Task| match &t.step {
            Step::Equip { .. } => -1,
            Step::Run { site, recipe } => {
                let r = &self.spec().recipes[recipe];
                r.outputs.keys().filter_map(|o| self.unit.get(&place(site, o))).min().copied().unwrap_or(0)
            }
            Step::Haul { to, resource, .. } => self.unit.get(&place(to, resource)).copied().unwrap_or(0),
        };
        tasks.sort_by_key(|t| (depth(t), t.step.clone()));
        loop {
            let state = &world.state;
            if state.stock(&self.goal.site, &self.goal.resource, 0) >= self.goal.qty {
                return Ok(Plan { entries, energy });
            }
            for t in &mut tasks {
                if t.job.is_some_and(|j| !state.jobs.contains_key(&j)) {
                    let job = t.job.take();
                    if t.asset.is_none() {
                        t.asset = state.assets.iter().find(|(_, a)| Some(a.made_by) == job).map(|(id, _)| *id);
                    }
                }
            }
            tasks.retain(|t| t.job.is_some() || !t.stages.is_empty() || matches!(t.step, Step::Haul { .. }));
            let mut blocked: Option<Need> = None;
            let mut started = false;
            for hold in [patient, false] {
                blocked = None;
                let mut i = 0;
                while i < tasks.len() {
                    let coming: BTreeSet<Place> = tasks
                        .iter()
                        .filter_map(|t| match &t.step {
                            Step::Equip { site, kind, .. } => Some((site, kind)),
                            _ => None,
                        })
                        .flat_map(|(s, k)| self.spec().kinds[k].capabilities.iter().map(move |c| place(s, c)))
                        .collect();
                    match self.attempt(&world, &tasks[i], &coming, hold) {
                        Ok(Some(command)) => match world.apply(command) {
                            Ok(entry) => {
                                started = true;
                                for e in &entry.events {
                                    if let Event::JobStarted { job, energy: used, .. } = e {
                                        tasks[i].job = Some(*job);
                                        energy += used;
                                    }
                                }
                                entries.push(entry);
                                if matches!(tasks[i].step, Step::Haul { .. }) {
                                    tasks.remove(i);
                                    continue;
                                }
                                tasks[i].stages.remove(0);
                            }
                            Err(why) => {
                                let site = Self::site_of(&tasks[i].step).to_string();
                                let need = if why.contains("energy") { Need::Energy(site) } else { Need::Space };
                                blocked.get_or_insert(need);
                            }
                        },
                        Ok(None) => {}
                        Err(need) => drop(blocked.get_or_insert(need)),
                    }
                    i += 1;
                }
                if started || !world.state.jobs.is_empty() || !world.state.shipments.is_empty() {
                    break;
                }
            }
            let s = &world.state;
            let events = s.jobs.values().map(|j| j.end).chain(s.shipments.values().map(|x| x.arrives));
            let to = match (events.min(), blocked) {
                (Some(t), _) => t,
                (None, Some(Need::Energy(site))) => {
                    let full = s.sites[&site].energy >= self.spec().sites[&site].energy_store;
                    if full || self.supply(&site, node) == 0 {
                        return Err(Need::Energy(site));
                    }
                    s.tick + 1
                }
                (None, Some(need)) => return Err(need),
                (None, None) => return Err(Need::Material(place(&self.goal.site, &self.goal.resource), 1)),
            };
            if to > self.goal.deadline {
                return Err(Need::Time(String::new(), String::new()));
            }
            entries.push(world.apply(Command::Advance { to }).expect("time advances"));
        }
    }

    /// The next command of a task, `None` if it merely has to wait.
    fn attempt(&self, world: &World, t: &Task, coming: &BTreeSet<Place>, hold: bool) -> Result<Option<Command>, Need> {
        let s = &world.state;
        if t.job.is_some() {
            return Ok(None);
        }
        if let Step::Haul { from, to, resource, qty } = &t.step {
            if s.stock(from, resource, 0) < *qty {
                return Err(Need::Material(place(from, resource), qty - s.stock(from, resource, 0)));
            }
            let need = self.spec().resources[resource].mass_g * qty;
            let vehicle = s.assets.iter().find(|(id, a)| {
                a.site == *from
                    && a.status == AssetStatus::Available
                    && self.spec().kinds[&a.kind].haul_g >= need
                    && s.load(**id) == 0
            });
            return Ok(vehicle.map(|(id, _)| {
                let resources = [(resource.clone(), *qty)].into();
                let leg = Consignment { from: from.clone(), to: to.clone(), vehicle: *id, resources, assets: vec![] };
                Command::Ship { legs: vec![leg] }
            }));
        }
        let Some(recipe) = t.stages.first() else { return Ok(None) };
        let site = Self::site_of(&t.step).to_string();
        let r = &self.spec().recipes[recipe];
        let mut inputs = r.inputs.clone();
        let build = matches!(r.effect, Effect::Build { .. });
        let mut design = None;
        if let Step::Equip { kind, levels, .. } = &t.step {
            if !levels.is_empty() {
                design = Some(s.designs.iter().find(|(_, d)| d.kind == *kind && d.levels == *levels).map_or_else(
                    || {
                        let tag: String = levels.iter().map(|(a, l)| format!("-{a}{l}")).collect();
                        format!("{kind}{tag}")
                    },
                    |(name, _)| name.clone(),
                ));
                if build {
                    for (i, n) in self.spec().added_inputs(kind, levels) {
                        *inputs.entry(i).or_default() += n;
                    }
                }
            }
        }
        let mut tools: Vec<u64> = vec![];
        for u in &r.uses {
            let fit: Vec<_> = s
                .assets
                .iter()
                .filter(|(id, a)| {
                    a.site == site
                        && a.status == AssetStatus::Available
                        && a.precision >= u.min_precision
                        && !tools.contains(id)
                        && self.spec().kinds[&a.kind].capabilities.contains(&u.capability)
                })
                .collect();
            let promised = coming.contains(&place(&site, &u.capability));
            if fit.is_empty() && !promised {
                return Err(Need::Capability(site, u.capability.clone()));
            }
            let wait = hold && promised && matches!(t.step, Step::Run { .. });
            let free = fit.iter().filter(|(id, a)| s.load(**id) < self.spec().kinds[&a.kind].slots);
            let best = free.min_by_key(|(id, a)| {
                let p = world.performance(&a.kind, a.design.as_deref());
                (p.energy_pct * 100 / p.speed_pct, Reverse(a.health), **id)
            });
            match best {
                Some((id, _)) if !wait => tools.push(**id),
                None if fit.is_empty() && !wait => return Err(Need::Capability(site, u.capability.clone())),
                _ => return Ok(None),
            }
        }
        for (i, n) in &inputs {
            let have = s.stock(&site, i, r.min_grade);
            if have < *n {
                return Err(Need::Material(place(&site, i), n - have));
            }
        }
        for (i, n) in &r.extracts {
            let have = s.sites[&site].reserves.get(i).copied().unwrap_or(0);
            if have < *n {
                return Err(Need::Material(ground(&site, i), n - have));
            }
        }
        Ok(Some(match (&r.effect, &t.step) {
            (Effect::Research { kind }, Step::Equip { levels, .. }) => {
                let parent = s.designs.iter().filter(|(_, d)| d.kind == *kind).map(|(n, _)| n.clone()).next_back();
                let (design, levels) = (design.expect("research has levels"), levels.clone());
                Command::Research { site, recipe: recipe.clone(), tools, design, levels, parent }
            }
            _ => {
                let target = r.effect.target_kind().and(t.asset);
                let design = design.filter(|_| build);
                Command::Start { site, recipe: recipe.clone(), tools, target, design }
            }
        }))
    }
}

struct Task {
    step: Step,
    stages: Vec<String>,
    asset: Option<u64>,
    job: Option<u64>,
}

/// What a planner knows: the public world, plus the axis truths its own
/// validation experiments have revealed.
fn observe(real: &World) -> World {
    let mut spec = real.spec.public();
    for d in real.state.designs.values() {
        let Some(measured) = &d.measured else { continue };
        let kind = &real.spec.kinds[&d.kind];
        for axis in d.levels.keys() {
            let effect = kind.axes[axis].effect;
            let reading = |p: &Performance| match effect {
                AxisEffect::Life => p.life,
                AxisEffect::Speed => p.speed_pct,
                AxisEffect::Energy => p.energy_pct,
                AxisEffect::Generation => p.generates,
            };
            // Smallest correction of the declared gain that explains the reading.
            let explains = |t: &i64| reading(&kind.performance(&d.levels, |_| *t)) == reading(measured);
            if let Some(t) = (0..=300).flat_map(|k| [100 - k, 100 + k]).find(explains) {
                spec.hidden.truth_pct.insert(format!("{}/{axis}", d.kind), t);
            }
        }
    }
    // What machines supply depends on the truth just changed.
    let mut state = real.state.clone();
    state.index = crate::index::Index::of(&state, &spec);
    World { spec: Arc::new(spec), state, seq: real.seq, chain: real.chain.clone() }
}

#[derive(Clone, Debug, Serialize)]
pub struct Discovery {
    pub id: String,
    pub family: String,
    /// `solved`, `exhausted` (no candidate left) or `search_limit`.
    pub status: String,
    /// A documented route, B new combination of primitives, C synthesized
    /// design, D design revised by its own validation experiment.
    pub class: Option<char>,
    pub energy: i64,
    pub finished: i64,
    pub replans: usize,
    /// Every design paid for, including those the experiment refuted.
    pub designs: BTreeMap<String, bool>,
    pub effort: Effort,
    pub commands: Vec<Command>,
}

fn classify(p: &Problem, commands: &[Command], refuted: bool) -> char {
    let mut new = false;
    for c in commands {
        match c {
            Command::Research { .. } => return if refuted { 'D' } else { 'C' },
            Command::Start { recipe, .. } | Command::Order { recipe, .. } => new |= !p.library.contains(recipe),
            Command::Ship { .. } => new = true,
            Command::Advance { .. } | Command::Cancel { .. } => {}
        }
    }
    if new {
        'B'
    } else {
        'A'
    }
}

/// Discover, execute and, where reality disagrees, rediscover.
pub fn solve(p: &Problem) -> Result<Discovery, String> {
    let mut real = World::new(p.spec.clone())?;
    let mut effort = Effort::default();
    let mut commands = vec![];
    let mut status = "search_limit";
    let mut replans = 0;
    let reached = |w: &World| w.state.stock(&p.goal.site, &p.goal.resource, 0) >= p.goal.qty;
    while replans <= REPLANS {
        let view = observe(&real);
        let before = effort.nodes;
        let mut stock: BTreeMap<Place, i64> = BTreeMap::new();
        let mut machines = vec![];
        let s = &view.state;
        for (site, x) in &s.sites {
            for (r, lots) in &x.lots {
                *stock.entry(place(site, r)).or_default() += lots.iter().map(|l| l.qty).sum::<i64>();
            }
            let left = (p.goal.deadline - s.tick).max(0);
            for (r, v) in &view.spec.sites[site].reserves {
                stock.insert(ground(site, r), (x.reserves[r] + v.regen * left).max(x.reserves[r]));
            }
        }
        for j in s.jobs.values() {
            for (r, n) in view.spec.recipes[&j.recipe].outputs.iter().filter(|_| !view.spec.recipes[&j.recipe].exports)
            {
                *stock.entry(place(&j.site, r)).or_default() += n;
            }
        }
        for x in s.shipments.values() {
            for (r, lots) in &x.lots {
                *stock.entry(place(&x.to, r)).or_default() += lots.iter().map(|l| l.qty).sum::<i64>();
            }
        }
        let commissioning = |id: &u64| {
            let on = |j: &crate::kernel::Job| matches!(view.spec.recipes[&j.recipe].effect, Effect::Commission { .. });
            s.jobs.values().any(|j| j.target == Some(*id) && on(j))
        };
        for (id, a) in &s.assets {
            if a.status == AssetStatus::Available || commissioning(id) {
                let performance = view.performance(&a.kind, a.design.as_deref());
                let (site, kind) = (a.site.clone(), a.kind.clone());
                machines.push(Machine { site, kind, performance, precision: a.precision });
            }
        }
        let unit = BTreeMap::new();
        let mut search = Search { world: &view, goal: &p.goal, stock, machines, unit, effort: &mut effort };
        let Some(plan) = search.plan() else {
            let limited = effort.nodes - before > NODES || effort.simulations >= SIMULATIONS;
            status = if limited { "search_limit" } else { "exhausted" };
            break;
        };
        for expected in plan.entries {
            let Ok(entry) = real.apply(expected.command.clone()) else { break };
            commands.push(entry.command);
            if entry.events != expected.events {
                break;
            }
        }
        if reached(&real) && real.state.tick <= p.goal.deadline {
            status = "solved";
            break;
        }
        replans += 1;
    }
    let nominal = |d: &crate::kernel::Design| p.spec.kinds[&d.kind].performance(&d.levels, |_| 100);
    let designs: BTreeMap<String, bool> = real
        .state
        .designs
        .iter()
        .map(|(n, d)| (n.clone(), d.measured.as_ref().is_some_and(|m| *m == nominal(d))))
        .collect();
    let solved = status == "solved";
    Ok(Discovery {
        id: p.id.clone(),
        family: p.family.clone(),
        status: status.into(),
        class: solved.then(|| classify(p, &commands, replans > 0 && designs.values().any(|ok| !ok))),
        energy: real.state.sites.values().map(|s| s.energy_ledger.used).sum(),
        finished: real.state.tick,
        replans,
        designs,
        effort,
        commands,
    })
}

/// Accept a proposed command list only by executing it: every command must be
/// legal and the goal must be in stock by its deadline.
pub fn check(p: &Problem, commands: &[Command]) -> Result<(), String> {
    let mut world = World::new(p.spec.clone())?;
    for (i, c) in commands.iter().enumerate() {
        world.apply(c.clone()).map_err(|e| format!("command {i}: {e}"))?;
    }
    if world.state.tick > p.goal.deadline {
        return Err("too late".into());
    }
    let have = world.state.stock(&p.goal.site, &p.goal.resource, 0);
    if have < p.goal.qty {
        return Err(format!("only {have} of {}", p.goal.qty));
    }
    Ok(())
}
