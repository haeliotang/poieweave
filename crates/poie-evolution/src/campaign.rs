// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Carrying out a plan on a network: every site starts what it can with what
//! it has, and sends what is wanted elsewhere. The kernel decides what
//! happened. Contract: `audit/iccr3/round57/DEFINITIONS.md`.

use crate::kernel::{AssetStatus, Command, Consignment, Entry, Event, World};
use crate::network::{Demand, HAUL, KITS};
use crate::scale::{closure, impossible, plan, Bound, Effort, Net, Plan};
use crate::spec::Amounts;
use crate::store::DurableWorld;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Work of one site that is still to be started.
#[derive(Default)]
struct Duties {
    /// Recipe, batches left, batches planned.
    batches: Vec<(usize, i64, i64)>,
    /// Road, good, pieces left, pieces planned.
    loads: Vec<(usize, usize, i64, i64)>,
    /// Good, pieces customers still wait for.
    uses: Vec<(usize, i64)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ran {
    /// When the last customer was served.
    pub served: i64,
    pub ended: i64,
    pub jobs: u64,
    pub trips: u64,
    pub repairs: u64,
    pub aborted: u64,
    pub most_jobs_at_once: usize,
    pub most_trips_at_once: usize,
    /// Why it stopped before nothing was left to do.
    pub interrupted: Option<String>,
}

/// Where commands go: a plain world, or one that writes a journal first.
pub trait Carrier {
    fn world(&self) -> &World;
    fn perform(&mut self, command: Command) -> Result<Entry, String>;
}

/// Runs until nothing moves and nothing can, or something unforeseen happens.
pub fn run(net: &Net, plan: &Plan, demands: &[Demand], on: &mut dyn Carrier) -> Result<Ran, String> {
    let goods: BTreeMap<&str, usize> = net.goods.iter().enumerate().map(|(i, g)| (g.as_str(), i)).collect();
    let places: BTreeMap<&str, usize> = net.sites.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut duties: Vec<Duties> = net.sites.iter().map(|_| Duties::default()).collect();
    for ((v, recipe), n) in &plan.batches {
        duties[*v].batches.push((*recipe, *n, *n));
    }
    for ((road, good), n) in &plan.loads {
        duties[net.roads[*road].from].loads.push((*road, *good, *n, *n));
    }
    for d in demands.iter().filter(|d| d.resource != "kit") {
        duties[d.site].uses.push((goods[d.resource.as_str()], d.pieces));
    }
    let start = on.world().state.tick;
    let mut out = Ran { served: start, ..Default::default() };
    let mut awake: BTreeSet<usize> = (0..net.sites.len()).collect();
    let mut later: BTreeSet<(i64, usize)> = BTreeSet::new();
    loop {
        for v in std::mem::take(&mut awake) {
            if serve(net, v, &mut duties[v], on, &mut out)? {
                later.insert((on.world().state.tick + 1, v));
            }
        }
        let state = &on.world().state;
        out.most_jobs_at_once = out.most_jobs_at_once.max(state.jobs.len());
        out.most_trips_at_once = out.most_trips_at_once.max(state.shipments.len());
        let next = [state.index.first_end(), state.index.first_arrival(), later.first().map(|(t, _)| *t)];
        let Some(to) = next.into_iter().flatten().min() else { break };
        // Whom an event concerns has to be known before it happens.
        let mut concerned: BTreeMap<u64, usize> = BTreeMap::new();
        for id in state.index.ending(to) {
            concerned.insert(id, places[state.jobs[&id].site.as_str()]);
        }
        for id in state.index.arriving(to) {
            let x = &state.shipments[&id];
            awake.insert(places[x.from.as_str()]);
            concerned.insert(id, places[x.to.as_str()]);
        }
        let entry = on.perform(Command::Advance { to })?;
        for e in &entry.events {
            match e {
                Event::JobCompleted { job, recipe, tick } => {
                    awake.extend(concerned.get(job));
                    if recipe.starts_with("use-") {
                        out.served = *tick;
                    }
                }
                Event::Arrived { shipment, .. } => awake.extend(concerned.get(shipment)),
                Event::JobAborted { .. } => out.aborted += 1,
                Event::Disturbed { .. } => out.interrupted = Some("disturbed".into()),
                _ => {}
            }
        }
        while later.first().is_some_and(|(t, _)| *t <= to) {
            awake.extend(later.pop_first().map(|(_, v)| v));
        }
        if out.interrupted.is_some() {
            break;
        }
    }
    out.ended = on.world().state.tick;
    Ok(out)
}

/// Starts and sends what one site can. Whether it only waits for energy or
/// for a reserve to refill, and should be asked again at the next tick.
fn serve(net: &Net, v: usize, duties: &mut Duties, on: &mut dyn Carrier, out: &mut Ran) -> Result<bool, String> {
    let name = &net.sites[v];
    let spec = on.world().spec.clone();
    let mut waits = false;
    let stock = |w: &World, good: usize| w.state.stock(name, &net.goods[good], i64::MIN);

    // Broken machines first: a kit, and they work again.
    let broken: Vec<(u64, String)> = (on.world().state.assets_at(name))
        .filter(|(id, a)| a.status == AssetStatus::Failed && on.world().state.load(*id) == 0)
        .filter(|(_, a)| a.max_health > spec.kinds[&a.kind].fatigue)
        .map(|(id, a)| (id, a.kind.clone()))
        .collect();
    for (id, kind) in broken {
        let recipe = format!("repair-{kind}");
        if on.world().state.stock(name, "kit", 0) > 0 {
            if on.world().state.sites[name].energy < spec.recipes[&recipe].energy {
                waits = true;
                continue;
            }
            on.perform(Command::Start { site: name.clone(), recipe, tools: vec![], target: Some(id), design: None })?;
            out.repairs += 1;
        }
    }

    for (good, left) in &mut duties.uses {
        while *left > 0 && stock(on.world(), *good) > 0 {
            if on.world().state.sites[name].energy < 1 {
                waits = true;
                break;
            }
            let recipe = format!("use-{}", net.goods[*good]);
            on.perform(Command::Start { site: name.clone(), recipe, tools: vec![], target: None, design: None })?;
            out.jobs += 1;
            *left -= 1;
        }
    }

    let free = |w: &World, kind_can: &dyn Fn(&str) -> bool| -> Vec<u64> {
        (w.state.assets_at(name))
            .filter(|(id, a)| a.status == AssetStatus::Available && kind_can(&a.kind) && w.state.load(*id) == 0)
            .map(|(id, _)| id)
            .collect()
    };
    // Whatever is furthest behind goes first.
    duties.batches.sort_by_key(|(recipe, left, all)| (-(left << 20) / all, *recipe));
    for (recipe, left, _) in &mut duties.batches {
        let r = &net.recipes[*recipe];
        let can = &spec.recipes[&r.name].uses[0].capability;
        if *left == 0 || r.inputs.iter().any(|(x, n)| stock(on.world(), *x) < *n) {
            continue;
        }
        let Some(tool) = free(on.world(), &|k| spec.kinds[k].capabilities.contains(can)).first().copied() else {
            continue;
        };
        let here = &on.world().state.sites[name];
        if here.energy < r.energy || r.extracts.is_some_and(|(x, n)| here.reserves[&net.goods[x]] < n) {
            waits = true;
            continue;
        }
        let recipe = r.name.clone();
        on.perform(Command::Start { site: name.clone(), recipe, tools: vec![tool], target: None, design: None })?;
        out.jobs += 1;
        *left -= 1;
    }

    duties.batches.retain(|(_, left, _)| *left > 0);
    duties.uses.retain(|(_, left)| *left > 0);
    duties.loads.retain(|(_, _, left, _)| *left > 0);
    if duties.loads.is_empty() {
        return Ok(waits);
    }
    let mut lorries = free(on.world(), &|k| spec.kinds[k].haul_g > 0);
    let blocked: BTreeSet<String> = on.world().state.sites[name].conditions.iter().map(|c| c.what.clone()).collect();
    while let Some(lorry) = lorries.pop() {
        // The road with most to carry, up to a full lorry.
        let mut ready: BTreeMap<usize, i64> = BTreeMap::new();
        for (road, good, left, _) in &duties.loads {
            *ready.entry(*road).or_default() += (*left).min(spare(net, on.world(), v, *good));
        }
        ready.retain(|road, n| *n > 0 && !blocked.contains(&format!("link:{}", net.sites[net.roads[*road].to])));
        let Some((road, _)) = ready.into_iter().max_by_key(|(road, n)| ((*n).min(HAUL), std::cmp::Reverse(*road)))
        else {
            break;
        };
        let (mut resources, mut room) = (Amounts::new(), HAUL);
        for (_, good, left, _) in duties.loads.iter_mut().filter(|l| l.0 == road) {
            let n = (*left).min(spare(net, on.world(), v, *good)).min(room);
            if n > 0 {
                resources.insert(net.goods[*good].clone(), n);
                *left -= n;
                room -= n;
            }
        }
        let energy = (HAUL - room) * net.roads[road].per_piece;
        if on.world().state.sites[name].energy < energy {
            for (_, good, left, _) in duties.loads.iter_mut().filter(|l| l.0 == road) {
                *left += resources.get(&net.goods[*good]).copied().unwrap_or(0);
            }
            waits = true;
            break;
        }
        let to = net.sites[net.roads[road].to].clone();
        let leg = Consignment { from: name.clone(), to, vehicle: lorry, resources, assets: vec![] };
        on.perform(Command::Ship { legs: vec![leg] })?;
        out.trips += 1;
    }
    Ok(waits)
}

/// What may leave a site: everything but the kits its own machines need.
fn spare(net: &Net, w: &World, v: usize, good: usize) -> i64 {
    let name = &net.goods[good];
    let have = w.state.stock(&net.sites[v], name, i64::MIN);
    if name == "kit" {
        (have - KITS).max(0)
    } else {
        have
    }
}

/// What customers still wait for, given what was exported before.
pub fn outstanding(world: &World, demands: &[Demand], before: &BTreeMap<String, Amounts>) -> Vec<Demand> {
    let sites: Vec<&String> = world.spec.sites.keys().collect();
    let mut out = vec![];
    for d in demands {
        let name = sites[d.site];
        let sent = |x: &Amounts| x.get(&d.resource).copied().unwrap_or(0);
        let recipe = format!("use-{}", d.resource);
        let now = world.state.jobs_at(name).filter(|(_, j)| j.recipe == recipe).count() as i64;
        let got = sent(&world.state.sites[name].exported) - before.get(name).map_or(0, sent) + now;
        if got < d.pieces {
            out.push(Demand { pieces: d.pieces - got, ..d.clone() });
        }
    }
    out
}

/// Kits missing where machines may come to need them.
pub fn upkeep(world: &World) -> Vec<Demand> {
    let mut due: BTreeMap<&str, i64> = BTreeMap::new();
    for x in world.state.shipments.values() {
        *due.entry(&x.to).or_default() += x.lots.get("kit").map_or(0, |l| l.iter().map(|l| l.qty).sum());
    }
    let missing = |(site, name): (usize, &String)| {
        let have = world.state.stock(name, "kit", 0) + due.get(name.as_str()).unwrap_or(&0);
        (have < KITS).then(|| Demand { site, resource: "kit".into(), pieces: KITS - have })
    };
    world.spec.sites.keys().enumerate().filter_map(missing).collect()
}

pub fn exported(world: &World) -> BTreeMap<String, Amounts> {
    let sites = world.state.sites.iter().filter(|(_, s)| !s.exported.is_empty());
    sites.map(|(n, s)| (n.clone(), s.exported.clone())).collect()
}

impl Carrier for World {
    fn world(&self) -> &World {
        self
    }
    fn perform(&mut self, command: Command) -> Result<Entry, String> {
        self.apply(command)
    }
}

/// Bytes of journal written and synced together, at least.
const TOGETHER: usize = 1 << 16;

/// Commands become durable many at a time and between two instants: after a
/// crash the world is as it was at the end of an earlier one. Nobody outside is
/// told of anything before the last `commit`.
impl Carrier for DurableWorld {
    fn world(&self) -> &World {
        &self.world
    }
    fn perform(&mut self, command: Command) -> Result<Entry, String> {
        if matches!(command, Command::Advance { .. }) && self.staged() >= TOGETHER {
            self.commit()?;
        }
        self.stage(command)
    }
}

/// Plans made for one campaign before giving up.
const PLANS: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Campaign {
    pub start: i64,
    /// Pieces wanted, and pieces used up by customers.
    pub wanted: i64,
    pub met: i64,
    pub bound: Bound,
    pub plans: usize,
    pub disturbed: usize,
    /// Demands nothing can meet, by the last plan, with the pieces missing.
    pub impossible: Vec<Demand>,
    /// Demands not met although it may be possible.
    pub unresolved: Vec<Demand>,
    pub settled: u64,
    /// Plans the limit on states made coarser.
    pub limited: usize,
    /// Most pieces planned in one go.
    pub group: i64,
    pub runs: Vec<Ran>,
}

/// Seconds spent, by stage.
pub type Spent = BTreeMap<String, f64>;

pub fn timed<T>(spent: &mut Spent, stage: &str, work: impl FnOnce() -> T) -> T {
    let clock = std::time::Instant::now();
    let out = work();
    *spent.entry(stage.into()).or_default() += clock.elapsed().as_secs_f64();
    out
}

/// Serves customers, planning anew from what is there whenever something
/// unforeseen happens or a plan comes to a standstill.
pub fn campaign(
    demands: &[Demand],
    effort: &Effort,
    on: &mut dyn Carrier,
    spent: &mut Spent,
) -> Result<(Campaign, Option<(Net, Plan)>), String> {
    let before = exported(on.world());
    let wanted: i64 = demands.iter().map(|d| d.pieces).sum();
    let mut out = Campaign { start: on.world().state.tick, wanted, ..Default::default() };
    let mut first = None;
    loop {
        let open = outstanding(on.world(), demands, &before);
        let missing: i64 = open.iter().map(|d| d.pieces).sum();
        let calm = out.runs.last().is_none_or(|r| r.interrupted.is_none());
        let idle = out.runs.last().is_some_and(|r| r.jobs + r.trips + r.repairs == 0);
        if out.plans > 0 && calm || out.plans == PLANS {
            let net = Net::at_best(on.world());
            let never = impossible(&net, &closure(&net), &open);
            let roads = on.world().state.index.with_conditions();
            let lapse = roads.flat_map(|s| on.world().state.sites[s].conditions.iter().map(|c| c.until)).min();
            // Done, hopeless, or nothing left to wait for.
            if never.len() == open.len() || idle && lapse.is_none() || out.plans == PLANS {
                for (i, d) in open.into_iter().enumerate() {
                    if never.contains(&i) { &mut out.impossible } else { &mut out.unresolved }.push(d);
                }
                out.met = wanted - missing;
                return Ok((out, first));
            }
            if let (true, Some(to)) = (idle, lapse) {
                on.perform(Command::Advance { to })?;
            }
        }
        let mut want = open;
        want.extend(upkeep(on.world()));
        // The bound is about the customers, from the start.
        let again = out.plans > 0;
        let effort = Effort { rounds: if again { 0 } else { effort.rounds }, ..effort.clone() };
        let net = Net::of(on.world());
        let p = timed(spent, if again { "replan" } else { "plan" }, || plan(&net, &want, &effort));
        out.plans += 1;
        out.settled += p.settled;
        out.limited += p.limited as usize;
        out.group = out.group.max(p.group);
        let ran = timed(spent, "execute", || run(&net, &p.plan, &want, on))?;
        out.disturbed += ran.interrupted.is_some() as usize;
        out.runs.push(ran);
        if !again {
            out.bound = p.bound;
            first = Some((net, p.plan));
        }
    }
}
