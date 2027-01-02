// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Planning for networks of many sites: who makes what, over which roads it
//! travels, and how soon it could possibly be done. Integers throughout.
//! Contract: `audit/iccr3/round57/DEFINITIONS.md`.

use crate::kernel::{Asset, AssetStatus, World};
use crate::network::{Demand, HAUL, KITS};
use crate::spec::Effect;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};

/// Never: later than any time, dearer than any price.
pub const NEVER: i64 = i64::MAX / 4;
/// Fractions of a tick.
const FINE: i64 = 64;
/// A limit that matters least costs one, one that matters most 2^RANGE.
const RANGE: i64 = 18;
const ONE: i64 = 1 << 20;

pub struct Recipe {
    pub name: String,
    pub inputs: Vec<(usize, i64)>,
    pub extracts: Option<(usize, i64)>,
    pub output: usize,
    pub pieces: i64,
    pub duration: i64,
    pub energy: i64,
}

pub struct Road {
    pub from: usize,
    pub to: usize,
    pub delay: i64,
    pub per_piece: i64,
}

/// What a limited thing gives: an initial amount and so much per tick.
#[derive(Clone, Debug)]
pub struct Limit {
    pub what: String,
    pub first: i64,
    pub rate: i64,
}

/// A recipe at a site where a machine for it stands.
pub struct Spot {
    pub recipe: usize,
    pub machine: usize,
    /// The reserve it draws on.
    pub reserve: Option<usize>,
}

/// The world as the planner sees it at one moment.
pub struct Net {
    pub sites: Vec<String>,
    pub goods: Vec<String>,
    pub recipes: Vec<Recipe>,
    pub spots: Vec<Vec<Spot>>,
    pub roads: Vec<Road>,
    pub out: Vec<Vec<usize>>,
    pub into: Vec<Vec<usize>>,
    pub limits: Vec<Limit>,
    /// Limits by site: the lorries' time in piece-ticks, and the energy.
    pub lorries: Vec<Option<usize>>,
    pub energy: Vec<usize>,
    /// Goods at hand or sure to appear: good * sites + site.
    pub stock: Vec<i64>,
}

impl Net {
    pub fn at(&self, good: usize, site: usize) -> usize {
        good * self.sites.len() + site
    }

    pub fn good(&self, name: &str) -> Option<usize> {
        self.goods.iter().position(|g| g == name)
    }

    /// Only what a planner may know: never the disturbances to come.
    pub fn of(world: &World) -> Net {
        Net::seen(world, false)
    }

    /// The same once every closed road is open and every broken machine that
    /// can be repaired is: what this does not allow, nothing will.
    pub fn at_best(world: &World) -> Net {
        Net::seen(world, true)
    }

    fn seen(world: &World, hopeful: bool) -> Net {
        let (spec, state) = (&world.spec, &world.state);
        let sites: Vec<String> = spec.sites.keys().cloned().collect();
        let place: BTreeMap<&str, usize> = sites.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        let goods: Vec<String> = spec.resources.keys().cloned().collect();
        let good: BTreeMap<&str, usize> = goods.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        let recipes: Vec<Recipe> = (spec.recipes.iter())
            .filter(|(_, r)| matches!(r.effect, Effect::Transform) && !r.exports && r.uses.len() == 1)
            .map(|(name, r)| {
                let (output, pieces) = r.outputs.iter().next().expect("one product");
                Recipe {
                    name: name.clone(),
                    inputs: r.inputs.iter().map(|(x, n)| (good[x.as_str()], *n)).collect(),
                    extracts: r.extracts.iter().next().map(|(x, n)| (good[x.as_str()], *n)),
                    output: good[output.as_str()],
                    pieces: *pieces,
                    duration: r.duration,
                    energy: r.energy,
                }
            })
            .collect();
        let numbered: BTreeMap<String, usize> = recipes.iter().enumerate().map(|(i, r)| (r.name.clone(), i)).collect();
        let size = sites.len();
        let mut net = Net {
            spots: vec![],
            roads: vec![],
            out: vec![vec![]; size],
            into: vec![vec![]; size],
            limits: vec![],
            lorries: vec![],
            energy: vec![],
            stock: vec![0; goods.len() * size],
            sites: sites.clone(),
            goods: goods.clone(),
            recipes,
        };
        let kit = good["kit"];
        for (v, (name, s)) in spec.sites.iter().enumerate() {
            let here = &state.sites[name];
            for (r, lots) in &here.lots {
                net.stock[good[r.as_str()] * size + v] += lots.iter().map(|l| l.qty).sum::<i64>();
            }
            let kits = net.stock[kit * size + v];
            let standing = |kind: &str| -> i64 {
                let usable = |a: &Asset| match a.status {
                    AssetStatus::Available => true,
                    AssetStatus::Failed => a.max_health > spec.kinds[kind].fatigue && (hopeful || kits > 0),
                    _ => false,
                };
                state.assets_at(name).filter(|(_, a)| a.kind == kind && usable(a)).count() as i64
            };
            net.limits.push(Limit { what: format!("energy/{name}"), first: here.energy, rate: s.energy_inflow });
            net.energy.push(net.limits.len() - 1);
            let lorries = standing("truck");
            net.lorries.push((lorries > 0).then_some(net.limits.len()));
            if lorries > 0 {
                net.limits.push(Limit { what: format!("lorries/{name}"), first: 0, rate: lorries * HAUL });
            }
            let (mut machines, mut reserves, mut spots) = (BTreeMap::new(), BTreeMap::new(), vec![]);
            for recipe in s.authorized.iter().filter_map(|r| numbered.get(r)) {
                let r = &spec.recipes[&net.recipes[*recipe].name];
                let wanted = &r.uses[0].capability;
                let kind = spec.kinds.iter().find(|(_, k)| k.capabilities.contains(wanted)).expect("a maker").0;
                if standing(kind) == 0 {
                    continue;
                }
                let machine = *machines.entry(kind).or_insert_with(|| {
                    net.limits.push(Limit { what: format!("machine/{name}/{kind}"), first: 0, rate: 1 });
                    net.limits.len() - 1
                });
                let reserve = net.recipes[*recipe].extracts.map(|(x, _)| {
                    *reserves.entry(x).or_insert_with(|| {
                        let of = &net.goods[x];
                        let first = here.reserves[of];
                        net.limits.push(Limit {
                            what: format!("reserve/{name}/{of}"),
                            first,
                            rate: s.reserves[of].regen,
                        });
                        net.limits.len() - 1
                    })
                });
                spots.push(Spot { recipe: *recipe, machine, reserve });
            }
            net.spots.push(spots);
        }
        // What is being made or is under way counts where it will appear.
        for j in state.jobs.values() {
            let r = &spec.recipes[&j.recipe];
            for (x, n) in r.outputs.iter().filter(|_| !r.exports) {
                net.stock[good[x.as_str()] * size + place[j.site.as_str()]] += n;
            }
        }
        for x in state.shipments.values() {
            for (r, lots) in &x.lots {
                net.stock[good[r.as_str()] * size + place[x.to.as_str()]] += lots.iter().map(|l| l.qty).sum::<i64>();
            }
        }
        // Spare kits stay with the machines they are for.
        (0..size).for_each(|v| net.stock[kit * size + v] = (net.stock[kit * size + v] - KITS).max(0));
        for l in &spec.links {
            let (from, to) = (place[l.from.as_str()], place[l.to.as_str()]);
            let blocked = format!("link:{}", l.to);
            if net.lorries[from].is_some()
                && (hopeful || !state.sites[&l.from].conditions.iter().any(|c| c.what == blocked))
            {
                net.out[from].push(net.roads.len());
                net.into[to].push(net.roads.len());
                net.roads.push(Road { from, to, delay: l.delay, per_piece: l.energy_per_kg });
            }
        }
        net
    }
}

/// How a piece of some good comes to be at some site most cheaply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    None,
    Stock,
    Make(u32),
    Bring(u32),
}

pub struct Labels {
    pub cost: Vec<i64>,
    pub way: Vec<Way>,
    /// States in the order in which they became final.
    pub order: Vec<u32>,
    /// Inputs still missing for every recipe at every site, and what those at
    /// hand cost; where a site's recipes begin.
    missing: Vec<(u32, i64)>,
    offset: Vec<usize>,
    /// Sites to look at, if not all.
    within: Vec<bool>,
}

/// Where and what to look for.
pub struct Scope<'a> {
    pub goods: &'a [bool],
    /// The sites to look at; none means all.
    pub sites: &'a [usize],
    /// Stop once these are found; none means everything.
    pub want: &'a [(usize, i64)],
}

/// What a batch and a journey cost. `Sum` adds up what the inputs cost,
/// otherwise the batch waits for the last of them.
pub trait Tariff {
    const SUM: bool;
    fn make(&self, site: usize, spot: &Spot, r: &Recipe) -> i64;
    fn bring(&self, road: &Road) -> i64;
}

/// Time alone.
pub struct Clock;
impl Tariff for Clock {
    const SUM: bool = false;
    fn make(&self, _: usize, _: &Spot, r: &Recipe) -> i64 {
        r.duration
    }
    fn bring(&self, road: &Road) -> i64 {
        road.delay
    }
}

/// Time, and the queue already waiting at every machine and for every lorry.
pub struct Queues<'a> {
    pub net: &'a Net,
    /// By limit, in ticks times `FINE`.
    pub wait: &'a [i64],
}
impl Tariff for Queues<'_> {
    const SUM: bool = false;
    fn make(&self, _: usize, spot: &Spot, r: &Recipe) -> i64 {
        r.duration * FINE + self.wait[spot.machine].max(spot.reserve.map_or(0, |x| self.wait[x]))
    }
    fn bring(&self, road: &Road) -> i64 {
        road.delay * FINE + self.wait[self.net.lorries[road.from].expect("a road with lorries")]
    }
}

/// Prices of everything limited.
pub struct Prices<'a> {
    pub net: &'a Net,
    pub of: &'a [i64],
}
impl Tariff for Prices<'_> {
    const SUM: bool = true;
    fn make(&self, site: usize, spot: &Spot, r: &Recipe) -> i64 {
        let drawn = spot.reserve.map_or(0, |x| self.of[x] * r.extracts.expect("drawn").1);
        r.duration * self.of[spot.machine] + r.energy * self.of[self.net.energy[site]] + drawn
    }
    fn bring(&self, road: &Road) -> i64 {
        let lorries = self.net.lorries[road.from].expect("a road with lorries");
        road.delay * self.of[lorries] + road.per_piece * self.of[self.net.energy[road.from]]
    }
}

/// Everything about every good at every site.
pub fn labels<T: Tariff>(net: &Net, tariff: &T, stock: &[i64], goods: &[bool]) -> Labels {
    let mut out = Labels::new(net);
    out.find(net, tariff, stock, &[], &Scope { goods, sites: &[], want: &[] });
    out
}

impl Labels {
    pub fn new(net: &Net) -> Labels {
        let mut offset = vec![0];
        net.spots.iter().for_each(|s| offset.push(offset[offset.len() - 1] + s.len()));
        let inputs = |spot: &Spot| (net.recipes[spot.recipe].inputs.len() as u32, 0);
        let states = net.goods.len() * net.sites.len();
        Labels {
            cost: vec![NEVER; states],
            way: vec![Way::None; states],
            order: vec![],
            missing: net.spots.iter().flatten().map(inputs).collect(),
            offset,
            within: vec![false; net.sites.len()],
        }
    }

    /// Forgets the last search, at the price of what it found.
    fn clear(&mut self, net: &Net) {
        let size = net.sites.len();
        for s in std::mem::take(&mut self.order) {
            let s = s as usize;
            (self.cost[s], self.way[s]) = (NEVER, Way::None);
            for (i, spot) in net.spots[s % size].iter().enumerate() {
                self.missing[self.offset[s % size] + i] = (net.recipes[spot.recipe].inputs.len() as u32, 0);
            }
        }
    }

    /// Knuth's generalisation of Dijkstra's algorithm: a good can be had at a
    /// site from stock once it is `ready`, by road, or from a batch whose
    /// inputs can all be had there. Labels round down, so they never exceed
    /// the true least cost. Returns whether everything wanted was found.
    pub fn find<T: Tariff>(&mut self, net: &Net, tariff: &T, stock: &[i64], ready: &[i64], scope: &Scope) -> bool {
        self.clear(net);
        let size = net.sites.len();
        let (some, everywhere) = (scope.goods, scope.sites.is_empty());
        let goods: Vec<usize> = (0..net.goods.len()).filter(|g| some[*g]).collect();
        let all: Vec<usize> = if everywhere { (0..size).collect() } else { vec![] };
        let sites = if everywhere { &all } else { scope.sites };
        sites.iter().for_each(|v| self.within[*v] = true);
        let mut sought: BTreeSet<usize> = scope.want.iter().map(|(s, _)| *s).collect();
        let mut heap = BinaryHeap::new();
        for v in sites.iter().copied() {
            for (i, spot) in net.spots[v].iter().enumerate() {
                let r = &net.recipes[spot.recipe];
                if r.inputs.is_empty() && some[r.output] {
                    let pieces = if T::SUM { r.pieces } else { 1 };
                    let cost = tariff.make(v, spot, r) / pieces;
                    heap.push(Reverse((cost, net.at(r.output, v) as u32, 1 + i as u32, false)));
                }
            }
            for s in goods.iter().map(|g| net.at(*g, v)).filter(|s| stock[*s] > 0) {
                heap.push(Reverse((ready.get(s).copied().unwrap_or(0), s as u32, 0, false)));
            }
        }
        while let Some(Reverse((cost, state, how, by_road))) = heap.pop() {
            let s = state as usize;
            if self.cost[s] < NEVER {
                continue;
            }
            self.cost[s] = cost;
            self.order.push(state);
            self.way[s] = match (how, by_road) {
                (x, true) => Way::Bring(x),
                (0, false) => Way::Stock,
                (x, false) => Way::Make(x - 1),
            };
            if sought.remove(&s) && sought.is_empty() {
                break;
            }
            let (good, v) = (s / size, s % size);
            for road in &net.out[v] {
                let to = net.roads[*road].to;
                let there = net.at(good, to);
                if self.within[to] && self.cost[there] == NEVER {
                    heap.push(Reverse((cost + tariff.bring(&net.roads[*road]), there as u32, *road as u32, true)));
                }
            }
            for (i, spot) in net.spots[v].iter().enumerate() {
                let r = &net.recipes[spot.recipe];
                let Some((_, n)) = r.inputs.iter().find(|(x, _)| *x == good) else { continue };
                let m = &mut self.missing[self.offset[v] + i];
                m.0 -= 1;
                m.1 = if T::SUM { m.1 + n * cost } else { m.1.max(cost) };
                if m.0 == 0 && some[r.output] && self.cost[net.at(r.output, v)] == NEVER {
                    let pieces = if T::SUM { r.pieces } else { 1 };
                    let cost = (m.1 + tariff.make(v, spot, r)) / pieces;
                    heap.push(Reverse((cost, net.at(r.output, v) as u32, 1 + i as u32, false)));
                }
            }
        }
        sites.iter().for_each(|v| self.within[*v] = false);
        sought.is_empty()
    }
}

/// The sites from which these can be reached soonest, at most so many.
fn around(net: &Net, want: &[(usize, i64)], most: usize) -> Vec<usize> {
    let size = net.sites.len();
    if size <= most {
        return vec![];
    }
    let (mut out, mut seen) = (vec![], BTreeSet::new());
    let mut heap: BinaryHeap<_> = want.iter().map(|(s, _)| Reverse((0, s % size))).collect();
    while let Some(Reverse((t, v))) = heap.pop() {
        if out.len() == most {
            break;
        }
        if seen.insert(v) {
            out.push(v);
            heap.extend(net.into[v].iter().map(|r| Reverse((t + net.roads[*r].delay, net.roads[*r].from))));
        }
    }
    out
}

/// Everything that goes into the goods somebody wants.
fn ingredients(net: &Net, want: &[(usize, i64)]) -> Vec<bool> {
    let mut out = vec![false; net.goods.len()];
    let mut open: Vec<usize> = want.iter().map(|(s, _)| s / net.sites.len()).collect();
    while let Some(good) = open.pop() {
        if !std::mem::replace(&mut out[good], true) {
            let makers = net.recipes.iter().filter(|r| r.output == good);
            open.extend(makers.flat_map(|r| r.inputs.iter().map(|(x, _)| *x)));
        }
    }
    out
}

/// Least time from having a good at a site to somebody using it up.
fn remaining(net: &Net, wanted: &[(usize, i64)]) -> Vec<i64> {
    let size = net.sites.len();
    let mut out = vec![NEVER; net.stock.len()];
    let mut heap: BinaryHeap<_> = wanted.iter().map(|(s, _)| Reverse((1, *s))).collect();
    while let Some(Reverse((t, s))) = heap.pop() {
        if out[s] <= t {
            continue;
        }
        out[s] = t;
        let (good, v) = (s / size, s % size);
        heap.extend(net.into[v].iter().map(|r| Reverse((t + net.roads[*r].delay, net.at(good, net.roads[*r].from)))));
        for r in net.spots[v].iter().map(|x| &net.recipes[x.recipe]).filter(|r| r.output == good) {
            heap.extend(r.inputs.iter().map(|(x, _)| Reverse((t + r.duration, net.at(*x, v)))));
        }
    }
    out
}

/// Ticks no schedule can use a limit in: before its first input can be there,
/// and after its last product can still be of use.
fn idle(net: &Net, first: &Labels, last: &[i64], shortest: i64) -> Vec<i64> {
    let mut out = vec![NEVER; net.limits.len()];
    for (v, spots) in net.spots.iter().enumerate() {
        for spot in spots {
            let r = &net.recipes[spot.recipe];
            let ready = r.inputs.iter().map(|(x, _)| first.cost[net.at(*x, v)]).max().unwrap_or(0);
            let o = &mut out[spot.machine];
            *o = (*o).min(ready + last[net.at(r.output, v)]);
        }
    }
    for road in &net.roads {
        let o = &mut out[net.lorries[road.from].expect("lorries")];
        for g in 0..net.goods.len() {
            *o = (*o).min(first.cost[net.at(g, road.from)] + last[net.at(g, road.to)]);
        }
    }
    (0..net.sites.len()).for_each(|v| out[net.energy[v]] = 0);
    net.spots.iter().flatten().filter_map(|s| s.reserve).for_each(|x| out[x] = 0);
    out.iter().map(|t| (*t).min(shortest)).collect()
}

/// What has to be done, in total; the sites decide when.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// Batches by site and recipe.
    pub batches: BTreeMap<(usize, usize), i64>,
    /// Pieces by road and good.
    pub loads: BTreeMap<(usize, usize), i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bound {
    /// No schedule meets every possible demand sooner.
    pub ticks: i64,
    pub critical_path: i64,
    /// Price of each limit: the proof.
    pub prices: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effort {
    /// Rounds that set prices.
    pub rounds: usize,
    /// Pieces of one product planned together, at least.
    pub group: i64,
    /// States to settle at most, a quarter of them for prices.
    pub limit: u64,
    /// Percent of the work laid on a machine or a lorry so far that the next
    /// piece is expected to wait for.
    pub queue: i64,
    /// Sites to look at first, those nearest to who wants something.
    pub region: usize,
}

pub struct Planned {
    pub plan: Plan,
    pub bound: Bound,
    /// Demands nothing can meet: the good can never be at that site.
    pub impossible: Vec<usize>,
    pub settled: u64,
    /// Price rounds done, and pieces planned together.
    pub rounds: usize,
    pub group: i64,
    /// Whether the limit on states made either coarser than asked for.
    pub limited: bool,
}

/// Dearer, the nearer a limit is to being the one everything waits for.
fn prices(net: &Net, used: &[i128], parts: i128) -> Vec<i64> {
    let need: Vec<i128> = (net.limits.iter().zip(used))
        .map(|(l, u)| ((u - l.first as i128 * parts).max(0) << 10) / (l.rate as i128 * parts))
        .collect();
    let most = need.iter().copied().max().unwrap_or(0).max(1);
    (net.limits.iter().zip(need))
        .map(|(l, n)| {
            let x = ((n * RANGE as i128) << 10) / most;
            let (whole, part) = ((x >> 10) as u32, (x & 1023) as i64);
            // Stores that last anyway are free.
            if n == 0 && l.first > 0 {
                0
            } else {
                ((ONE + (ONE >> 10) * part) << whole) / l.rate
            }
        })
        .collect()
}

/// Sends demands down the cheapest ways. What cannot be had as foreseen,
/// because stock ran out, is left over for the next round; what cannot be had
/// at all is dropped. `need` is zero before and after.
fn lay(
    net: &Net,
    l: &Labels,
    want: &[(usize, i64)],
    stock: &mut [i64],
    need: &mut [i64],
    plan: &mut Plan,
    whole: bool,
) -> Vec<(usize, i64)> {
    let size = net.sites.len();
    want.iter().for_each(|(s, n)| need[*s] += n);
    let mut left = vec![];
    for s in l.order.iter().rev().map(|s| *s as usize) {
        let mut n = std::mem::take(&mut need[s]);
        if n == 0 {
            continue;
        }
        if whole {
            let had = n.min(stock[s]);
            stock[s] -= had;
            n -= had;
        }
        let (good, v) = (s / size, s % size);
        match l.way[s] {
            _ if n == 0 => {}
            Way::Bring(road) => {
                *plan.loads.entry((road as usize, good)).or_default() += n;
                need[net.at(good, net.roads[road as usize].from)] += n;
            }
            Way::Make(spot) => {
                let recipe = net.spots[v][spot as usize].recipe;
                let r = &net.recipes[recipe];
                let batches = (n + r.pieces - 1) / r.pieces;
                *plan.batches.entry((v, recipe)).or_default() += batches;
                if whole {
                    stock[s] += batches * r.pieces - n;
                }
                r.inputs.iter().for_each(|(x, k)| need[net.at(*x, v)] += k * batches);
            }
            Way::Stock | Way::None => left.push((s, n)),
        }
    }
    want.iter().for_each(|(s, _)| need[*s] = 0);
    left
}

/// What a plan takes of every limit.
pub fn used(net: &Net, plan: &Plan) -> Vec<i128> {
    let mut out = vec![0i128; net.limits.len()];
    for ((v, recipe), n) in &plan.batches {
        let spot = net.spots[*v].iter().find(|s| s.recipe == *recipe).expect("planned where possible");
        let r = &net.recipes[*recipe];
        out[spot.machine] += (n * r.duration) as i128;
        out[net.energy[*v]] += (n * r.energy) as i128;
        if let Some(x) = spot.reserve {
            out[x] += (n * r.extracts.expect("drawn").1) as i128;
        }
    }
    for ((road, _), n) in &plan.loads {
        let r = &net.roads[*road];
        out[net.lorries[r.from].expect("lorries")] += (n * r.delay) as i128;
        out[net.energy[r.from]] += (n * r.per_piece) as i128;
    }
    out
}

/// Opposite journeys of the same good cancel. Longer round trips may remain;
/// they can delay nothing but themselves.
fn cancel(net: &Net, plan: &mut Plan) {
    let back: BTreeMap<(usize, usize), usize> =
        net.roads.iter().enumerate().map(|(i, r)| ((r.from, r.to), i)).collect();
    let keys: Vec<(usize, usize)> = plan.loads.keys().copied().collect();
    for (road, good) in keys {
        let r = &net.roads[road];
        let Some(other) = back.get(&(r.to, r.from)).filter(|o| **o > road) else { continue };
        let both = plan.loads[&(road, good)].min(plan.loads.get(&(*other, good)).copied().unwrap_or(0));
        for key in [(road, good), (*other, good)].into_iter().filter(|_| both > 0) {
            *plan.loads.get_mut(&key).expect("loaded") -= both;
        }
    }
    plan.loads.retain(|_, n| *n > 0);
}

/// What can ever be where, and how soon at best.
pub fn closure(net: &Net) -> Labels {
    labels(net, &Clock, &net.stock, &vec![true; net.goods.len()])
}

/// Which demands nothing can meet.
pub fn impossible(net: &Net, closure: &Labels, demands: &[Demand]) -> Vec<usize> {
    let never = |d: &Demand| closure.cost[net.at(net.good(&d.resource).expect("a good"), d.site)] == NEVER;
    (0..demands.len()).filter(|i| never(&demands[*i])).collect()
}

pub fn plan(net: &Net, demands: &[Demand], effort: &Effort) -> Planned {
    let names: BTreeMap<&str, usize> = net.goods.iter().enumerate().map(|(i, g)| (g.as_str(), i)).collect();
    let state = |d: &Demand| net.at(names[d.resource.as_str()], d.site);
    let first = closure(net);
    let mut settled = first.order.len() as u64;
    let impossible = impossible(net, &first, demands);
    let wanted: Vec<(usize, i64)> = (demands.iter())
        .filter(|d| d.pieces > 0 && first.cost[state(d)] < NEVER)
        .map(|d| (state(d), d.pieces))
        .collect();
    let mut out = Planned {
        plan: Plan::default(),
        bound: Bound::default(),
        impossible,
        settled,
        rounds: 0,
        group: effort.group,
        limited: false,
    };
    if wanted.is_empty() {
        return out;
    }
    let shortest = wanted.iter().map(|(s, _)| first.cost[*s] + 1).max().expect("some");
    out.bound = Bound { ticks: shortest, critical_path: shortest, prices: vec![0; net.limits.len()] };
    let last = remaining(net, &wanted);
    let idle = idle(net, &first, &last, shortest);

    // Prices first: everybody goes the cheapest way, what is crowded becomes
    // dear, and every set of prices proves a bound.
    let none = vec![0; net.stock.len()];
    let mut need = none.clone();
    let mut total = vec![0i128; net.limits.len()];
    let needed = ingredients(net, &wanted);
    for round in 0..effort.rounds {
        if settled + first.order.len() as u64 > effort.limit / 4 {
            out.limited = true;
            break;
        }
        let of = prices(net, &total, round.max(1) as i128);
        let l = labels(net, &Prices { net, of: &of }, &none, &needed);
        settled += l.order.len() as u64;
        let whole: i128 = net.limits.iter().zip(&of).map(|(l, p)| l.rate as i128 * *p as i128).sum();
        let worth = |s: usize, n: i64| if l.cost[s] == NEVER { None } else { Some(n as i128 * l.cost[s] as i128) };
        // A good only to be had from stock has no price; then there is no proof.
        let gain: Option<i128> = wanted.iter().map(|(s, n)| worth(*s, *n)).sum();
        let held: i128 = (net.stock.iter().enumerate().filter(|(_, n)| **n > 0))
            .map(|(s, n)| *n as i128 * if last[s] == NEVER { 0 } else { l.cost[s].min(NEVER) as i128 })
            .sum();
        let store: i128 = net.limits.iter().zip(&of).map(|(l, p)| l.first as i128 * *p as i128).sum();
        let waits: i128 =
            (net.limits.iter().zip(&of).zip(&idle)).map(|((l, p), t)| l.rate as i128 * *p as i128 * *t as i128).sum();
        if let Some(gain) = gain {
            let surplus = gain - held - store + waits;
            let ticks = if surplus > 0 { ((surplus + whole - 1) / whole) as i64 } else { 0 };
            if ticks > out.bound.ticks {
                (out.bound.ticks, out.bound.prices) = (ticks, of);
            }
        }
        let mut flow = Plan::default();
        lay(net, &l, &wanted, &mut [], &mut need, &mut flow, false);
        total.iter_mut().zip(used(net, &flow)).for_each(|(t, u)| *t += u);
        out.rounds += 1;
    }

    // Then the plan, a few pieces at a time, product by product in turn, each
    // going where it is expected to be finished first behind everything laid
    // out before.
    let mut queues: BTreeMap<usize, VecDeque<(usize, i64)>> = BTreeMap::new();
    for (s, n) in &wanted {
        let parts = (0..*n).step_by(out.group as usize).map(|done| (*s, out.group.min(n - done)));
        queues.entry(s / net.sites.len()).or_default().extend(parts);
    }
    let mut stock = net.stock.clone();
    // When stock that is still to be made is expected.
    let mut ready = vec![0i64; stock.len()];
    let mut load = vec![0i128; net.limits.len()];
    let (before, mut passes) = (settled, 0);
    let mut l = Labels::new(net);
    while !queues.is_empty() {
        for good in queues.keys().copied().collect::<Vec<_>>() {
            // As many pieces at once as it takes to stay within the limit.
            let rest: i64 = queues.values().flatten().map(|(_, n)| n).sum();
            let mean = (settled - before).checked_div(passes).unwrap_or(0);
            while mean * (rest as u64).div_ceil(out.group as u64) > effort.limit.saturating_sub(settled)
                && out.group < rest
            {
                out.group *= 2;
                out.limited = true;
            }
            let queue = queues.get_mut(&good).expect("a product in turn");
            let (mut want, mut pieces) = (vec![], 0);
            while pieces < out.group {
                let Some((s, n)) = queue.pop_front() else { break };
                want.push((s, n));
                pieces += n;
            }
            let wait: Vec<i64> = (net.limits.iter().zip(&load))
                .map(|(l, u)| (u - l.first as i128).max(0) * (FINE * effort.queue) as i128 / (100 * l.rate) as i128)
                .map(|t| t as i64)
                .collect();
            let (tariff, goods) = (Queues { net, wait: &wait }, ingredients(net, &want));
            let mut region = effort.region.max(1);
            loop {
                let near = around(net, &want, region);
                let found = l.find(net, &tariff, &stock, &ready, &Scope { goods: &goods, sites: &near, want: &want });
                settled += l.order.len() as u64;
                if found || near.is_empty() {
                    break;
                }
                region *= 4;
            }
            passes += 1;
            let mut part = Plan::default();
            // What was counted on but is used up by now is looked for again.
            lay(net, &l, &want, &mut stock, &mut need, &mut part, true).into_iter().for_each(|w| queue.push_front(w));
            for (v, recipe) in part.batches.keys() {
                let s = net.at(net.recipes[*recipe].output, *v);
                ready[s] = ready[s].max(l.cost[s]);
            }
            load.iter_mut().zip(used(net, &part)).for_each(|(t, u)| *t += u);
            part.batches.into_iter().for_each(|(k, n)| *out.plan.batches.entry(k).or_default() += n);
            part.loads.into_iter().for_each(|(k, n)| *out.plan.loads.entry(k).or_default() += n);
        }
        queues.retain(|_, q| !q.is_empty());
    }
    cancel(net, &mut out.plan);
    out.settled = settled;
    out
}
