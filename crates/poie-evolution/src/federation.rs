// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Industrial federations (Gate 7). Every member has its own endowment,
//! machines, energy, know-how, planner and authority: it reads its own site
//! plus what linked neighbours tell it, and commands nothing but its own site.
//! Members are cooperative by construction: there are no prices to pay, no
//! strategic behaviour and no disagreement about facts.

use crate::experiments::{background, export, parallel};
use crate::kernel::{AssetStatus, Command, Consignment, Entry, Event, World};
use crate::planner::{act_locally, spare, Market, Policy, View};
use crate::spec::{Amounts, Disturbance, Effect, Scheduled, WorldSpec};
use crate::worlds::{federation, federation_kinds, Rng, STAGES};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

pub const ORGANISATIONS: [&str; 5] = ["autarky", "open", "specialist", "isolated", "concentrated"];
pub const SHOCKS: [&str; 4] = ["none", "hub", "other", "roads"];
pub const CYCLE: i64 = 50;
/// Goods per consumption batch and the share of a site's own demand it may
/// take before its customers have had as much.
const HEAD_START: i64 = 40;
/// Ticks without any delivery after which a supplier is no longer trusted.
const PATIENCE: i64 = 150;
const GRUDGE: i64 = 500;

pub type Founder = fn(usize, &str, &str, u64) -> (WorldSpec, Vec<Policy>);

/// The family of worlds a campaign is held in.
pub struct Realm {
    /// `(sites, organisation, endowment, seed)`.
    pub world: Founder,
    pub background: fn(u64, i64) -> Vec<Scheduled>,
    /// Production stages with their recipes; an empty list is machine building.
    pub stages: &'static [(&'static str, &'static [&'static str])],
    pub kinds: fn() -> Vec<String>,
    /// What members consume, and what a regional shock wipes out with it.
    pub product: &'static str,
    pub stocks: &'static [&'static str],
    /// The tradable form of energy.
    pub carrier: &'static str,
}

pub const SHOPS: Realm = Realm {
    world: federation,
    background,
    stages: &STAGES,
    kinds: federation_kinds,
    product: "goods",
    stocks: &["steel", "part", "module", "goods"],
    carrier: "cell-full",
};

/// What one member remembers. Everything here is local knowledge.
#[derive(Default)]
struct Member {
    policy: Option<Policy>,
    quotes: Amounts,
    /// Orders received: customer -> goods.
    book: BTreeMap<String, Amounts>,
    /// Supplier currently asked for a resource, and since when.
    asked: BTreeMap<String, (String, i64)>,
    distrust: BTreeMap<String, i64>,
    last_served: BTreeMap<String, i64>,
    goods_sent: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Outcome {
    pub organisation: String,
    pub sites: usize,
    pub endowment: String,
    pub shock: String,
    pub seed: u64,
    pub struck: Option<String>,
    pub goods: i64,
    /// Goods consumed per site.
    pub goods_by_site: Vec<i64>,
    /// Goods consumed by the federation during every tenth of the run.
    pub goods_by_tenth: Vec<i64>,
    /// Goods consumed per site during every tenth of the run.
    pub site_goods_by_tenth: Vec<Vec<i64>>,
    /// Batches of each production stage per site.
    pub stages_by_site: Vec<Vec<i64>>,
    pub shipments: i64,
    /// Atomic two-way exchanges among them.
    pub swaps: i64,
    pub shipped_kg: i64,
    pub machines_shipped: i64,
    pub cells_shipped: i64,
    pub haulage_energy: i64,
    pub energy_used: i64,
    pub ore_drawn: i64,
    pub machines_built: i64,
    pub min_generation: i64,
    /// Working machines whose makers stood at another site.
    pub foreign_machines: i64,
    pub supplier_switches: i64,
    /// Sites that consumed nothing during the last tenth.
    pub idle_sites: usize,
    pub state_sha256: String,
}

struct Trial<'a> {
    realm: &'a Realm,
    organisation: &'a str,
    sites: usize,
    endowment: &'a str,
    shock: &'a str,
    seed: u64,
}

fn name(i: usize) -> String {
    format!("s{i:02}")
}

struct Federation {
    world: World,
    entries: Vec<Entry>,
    members: BTreeMap<String, Member>,
    roads: BTreeMap<String, BTreeMap<String, i64>>,
    switches: i64,
    /// What each member knows of the world's rules.
    specs: BTreeMap<String, Arc<WorldSpec>>,
    product: &'static str,
}

impl Federation {
    fn new(spec: WorldSpec, policies: Vec<Policy>, product: &'static str) -> Federation {
        let mut roads: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
        for l in &spec.links {
            // Haulage as part of the delivered price: energy plus delay per kg.
            roads.entry(l.from.clone()).or_default().insert(l.to.clone(), l.energy_per_kg + l.delay / 5);
        }
        let member = |p: Policy| (p.site.clone(), Member { policy: Some(p), ..Default::default() });
        let members = policies.into_iter().map(member).collect();
        let specs = spec.sites.keys().map(|s| (s.clone(), View::local_spec(&spec, s).into())).collect();
        Federation {
            product,
            specs,
            world: World::new(spec).expect("valid federation"),
            entries: vec![],
            members,
            roads,
            switches: 0,
        }
    }

    fn view(&self, site: &str) -> View {
        View::local(&self.world, site, self.specs[site].clone())
    }

    fn neighbours(&self, site: &str) -> Vec<(String, i64)> {
        self.roads.get(site).into_iter().flatten().map(|(s, c)| (s.clone(), *c)).collect()
    }

    /// Quotes a member can see, delivered: resource -> (cost, supplier).
    fn offers(&self, site: &str) -> BTreeMap<String, (i64, String)> {
        let now = self.world.state.tick;
        let me = &self.members[site];
        let mut best: BTreeMap<String, (i64, String)> = BTreeMap::new();
        for (other, haul) in self.neighbours(site) {
            // Changing supplier has to be worth it.
            let usual = |r: &String| me.asked.get(r).is_some_and(|(s, _)| *s == other);
            let doubt = if me.distrust.get(&other).is_some_and(|t| *t > now) { 10 } else { 1 };
            for (r, cost) in &self.members[&other].quotes {
                let kg = self.world.spec.resources.get(r).map_or(10, |x| x.mass_g / 1000);
                let price = (cost * 11 / 10 + haul * kg * 1000) * doubt * if usual(r) { 4 } else { 5 } / 5;
                let offer = (price, other.clone());
                if best.get(r).is_none_or(|b| offer < *b) {
                    best.insert(r.clone(), offer);
                }
            }
        }
        best
    }

    /// One member looks at its site, acts, places orders and dispatches.
    fn turn(&mut self, site: &str) {
        let now = self.world.state.tick;
        self.judge_suppliers(site);
        let offers = self.offers(site);
        let me = &self.members[site];
        let mut policy = me.policy.clone().expect("member has a policy");
        let mut orders = Amounts::new();
        for (r, n) in me.book.values().flatten() {
            *orders.entry(r.clone()).or_default() += n;
        }
        // Whoever supplies something makes it: reselling would let orders chase
        // each other in circles.
        let quotes = offers.iter().filter(|(r, _)| !orders.contains_key(*r)).map(|(r, o)| (r.clone(), o.0)).collect();
        let since = |kind: &String| {
            let customers = me.book.iter().filter(|(_, o)| o.contains_key(kind)).map(|(c, _)| c);
            customers.filter_map(|c| self.members[c].asked.get(kind)).map(|(_, since)| *since).min().unwrap_or(now)
        };
        let mut queue: Vec<String> =
            orders.keys().filter(|k| self.world.spec.kinds.contains_key(*k)).cloned().collect();
        queue.sort_by_key(|k| (since(k), k.clone()));
        policy.market = Some(Market { quotes, orders, queue });
        // A supplier of goods serves its customers as well as itself.
        let eaten = self.world.state.sites[site].exported.get(self.product).copied().unwrap_or(0);
        let waiting = me.book.iter().filter(|(_, o)| o.get(self.product).is_some_and(|n| *n > 0));
        let least = waiting.map(|(c, _)| me.goods_sent.get(c).copied().unwrap_or(0)).min();
        if least.is_some_and(|sent| eaten > sent + HEAD_START) {
            policy.batches_per_cycle = 0;
        }
        let view = self.view(site);
        let (needs, quotes) = act_locally(&mut self.world, view, &policy, &mut self.entries);
        self.members.get_mut(site).expect("member").quotes = quotes;

        // Orders replace whatever this member had asked for before.
        for (other, _) in self.neighbours(site) {
            self.members.get_mut(&other).expect("neighbour").book.remove(site);
        }
        let mut asked = BTreeMap::new();
        for (r, n) in needs {
            let Some((_, supplier)) = offers.get(&r) else { continue };
            let book = &mut self.members.get_mut(supplier).expect("neighbour").book;
            book.entry(site.into()).or_default().insert(r.clone(), n);
            let since = match self.members[site].asked.get(&r) {
                Some((same, since)) if same == supplier => *since,
                Some(_) => {
                    self.switches += 1;
                    now
                }
                None => now,
            };
            asked.insert(r, (supplier.clone(), since));
        }
        self.members.get_mut(site).expect("member").asked = asked;
        self.dispatch(site);
    }

    /// Stop trusting a supplier that has been asked for long and sent nothing.
    fn judge_suppliers(&mut self, site: &str) {
        let now = self.world.state.tick;
        let coming: BTreeSet<&String> =
            self.world.state.shipments.values().filter(|x| x.to == site).map(|x| &x.from).collect();
        let me = self.members.get_mut(site).expect("member");
        for (supplier, since) in me.asked.values_mut() {
            if coming.contains(supplier) {
                *since = now;
            } else if now - *since > PATIENCE {
                me.distrust.insert(supplier.clone(), now + GRUDGE);
            }
        }
    }

    /// What `from` is willing and able to load for `to` right now.
    fn load(&self, from: &str, to: &str) -> Option<Consignment> {
        let me = &self.members[from];
        let order = me.book.get(to).filter(|o| !o.is_empty())?;
        let policy = me.policy.as_ref().expect("member has a policy");
        let view = self.view(from);
        let s = &view.state;
        if s.sites[from].conditions.iter().any(|c| c.what == format!("link:{to}")) {
            return None;
        }
        let ready = |id: &u64| s.assets[id].status == AssetStatus::Available && s.load(*id) == 0;
        let haul = |id: &u64| view.spec.kinds[&s.assets[id].kind].haul_g;
        let here: Vec<u64> = s.assets.iter().filter(|(_, a)| a.site == from).map(|(id, _)| *id).collect();
        let vehicle = *here.iter().filter(|id| ready(id) && haul(id) > 0).max_by_key(|id| s.assets[id].health)?;
        let mut room = haul(&vehicle);
        let mut leg =
            Consignment { from: from.into(), to: to.into(), vehicle, resources: Amounts::new(), assets: vec![] };
        let (mut asked_g, mut loaded_g) = (0, 0);
        for (kind, n) in order.iter().filter(|(k, _)| view.spec.kinds.contains_key(*k)) {
            let of_kind = |id: &&u64| s.assets[id].kind == *kind;
            let sound = |id: &&u64| {
                let life = view.spec.kinds[kind].life;
                s.assets[id].max_health * 100 >= life * policy.renew_pct
                    && s.assets[id].health * 100 >= life * policy.repair_pct
            };
            let working = here.iter().filter(of_kind).filter(|id| s.assets[id].status == AssetStatus::Available);
            let extra = working.count() as i64 - policy.fleet.get(kind).copied().unwrap_or(0);
            let mut spares: Vec<u64> =
                here.iter().filter(of_kind).filter(sound).filter(|id| ready(id) && **id != vehicle).copied().collect();
            spares.sort_by_key(|id| std::cmp::Reverse(s.assets[id].health));
            for id in spares.into_iter().take(extra.min(*n).max(0) as usize) {
                if s.assets[&id].mass_g <= room {
                    room -= s.assets[&id].mass_g;
                    leg.assets.push(id);
                }
            }
        }
        let kit = crate::planner::kit(&view, policy);
        for (r, n) in order.iter().filter(|(r, _)| view.spec.resources.contains_key(*r)) {
            let mass = view.spec.resources[r].mass_g.max(1);
            let n = (*n).min(spare(&view, policy, r, &kit)).min(room / mass);
            asked_g += order[r] * mass;
            if n > 0 {
                room -= n * mass;
                loaded_g += n * mass;
                leg.resources.insert(r.clone(), n);
            }
        }
        // A trip wears the truck: go for a machine or for a decent load.
        let worthwhile = !leg.assets.is_empty() || loaded_g > 0 && 2 * loaded_g >= asked_g.min(haul(&vehicle));
        worthwhile.then_some(leg)
    }

    fn dispatch(&mut self, site: &str) {
        let me = &self.members[site];
        // Those who build machines come first: everybody's future hangs on them.
        let builds = |c: &String| self.members[c].quotes.keys().any(|r| self.world.spec.kinds.contains_key(r));
        let mut customers: Vec<(bool, i64, String)> =
            me.book.keys().map(|c| (!builds(c), me.last_served.get(c).copied().unwrap_or(-1), c.clone())).collect();
        customers.sort();
        for (_, _, customer) in customers {
            // Every departure takes a truck, so this ends.
            while let Some(leg) = self.load(site, &customer) {
                // If the customer owes this site a load, both depart or neither.
                let mut legs = vec![leg];
                legs.extend(self.load(&customer, site));
                while !legs.is_empty() {
                    if let Ok(entry) = self.world.apply(Command::Ship { legs: legs.clone() }) {
                        self.entries.push(entry);
                        legs.iter().for_each(|leg| self.settle(leg));
                        break;
                    }
                    legs.pop();
                }
                if legs.is_empty() {
                    break;
                }
            }
        }
    }

    fn settle(&mut self, leg: &Consignment) {
        let me = self.members.get_mut(&leg.from).expect("member");
        me.last_served.insert(leg.to.clone(), self.world.state.tick);
        *me.goods_sent.entry(leg.to.clone()).or_default() += leg.resources.get(self.product).copied().unwrap_or(0);
        let order = me.book.get_mut(&leg.to).expect("an order was loaded");
        for (r, n) in &leg.resources {
            *order.get_mut(r).expect("ordered") -= n;
        }
        for id in &leg.assets {
            *order.get_mut(&self.world.state.assets[id].kind).expect("ordered") -= 1;
        }
        order.retain(|_, n| *n > 0);
    }

    /// Members whose own site just saw something happen.
    fn concerned(&self, events: &[Event], jobs: &BTreeMap<u64, String>) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for e in events {
            match e {
                Event::JobCompleted { job, .. } | Event::JobAborted { job, .. } => {
                    out.extend(jobs.get(job).cloned());
                }
                Event::Arrived { .. } | Event::Disturbed { .. } => return self.members.keys().cloned().collect(),
                _ => {}
            }
        }
        out
    }

    fn run(&mut self, until: i64) {
        let mut due: BTreeSet<String> = self.members.keys().cloned().collect();
        while self.world.state.tick < until {
            for site in due {
                self.turn(&site);
            }
            let s = &self.world.state;
            let poll = (s.tick / 10 + 1) * 10;
            let to = s.jobs.values().map(|j| j.end).min().unwrap_or(i64::MAX).min(poll).min(until);
            let jobs: BTreeMap<u64, String> = s.jobs.iter().map(|(id, j)| (*id, j.site.clone())).collect();
            let entry = self.world.apply(Command::Advance { to }).expect("time advances");
            due =
                if to == poll { self.members.keys().cloned().collect() } else { self.concerned(&entry.events, &jobs) };
            self.entries.push(entry);
        }
    }

    fn goods(&self) -> Vec<i64> {
        self.world.state.sites.values().map(|s| s.exported.get(self.product).copied().unwrap_or(0)).collect()
    }
}

/// Disturbances at every site, and one regional shock halfway.
fn weather(t: &Trial, ticks: i64) -> (Vec<Scheduled>, Option<String>) {
    let mut plan: Vec<Scheduled> = vec![];
    for i in 0..t.sites {
        let own = (t.realm.background)(t.seed * 1_000 + i as u64, ticks);
        plan.extend(own.into_iter().map(|d| Scheduled { site: name(i), ..d }));
    }
    let half = ticks / 2;
    // The same place is struck in every organisation of one seed: `hub` is
    // where the concentrated layout keeps its only machine builder, `other` a
    // site of another stage.
    let (layout, _) = (t.realm.world)(t.sites, "specialist", t.endowment, t.seed);
    let builder = |id: &String| matches!(layout.recipes[id].effect, Effect::Build { .. });
    let builds = |i: &usize| layout.sites[&name(*i)].authorized.iter().any(builder);
    let hub = (0..t.sites).find(builds).expect("somebody builds machines");
    let others: Vec<usize> = (0..t.sites).filter(|i| !builds(i)).collect();
    let struck = match t.shock {
        "none" => None,
        "hub" | "roads" => Some(hub),
        "other" => Some(*Rng(t.seed ^ 0x5C0C).pick(&others)),
        shock => panic!("unknown shock {shock}"),
    };
    if let Some(i) = struck {
        let at = |what| Scheduled { tick: half, site: name(i), what };
        if t.shock == "roads" {
            for j in 0..t.sites {
                for (from, to) in [(i, j), (j, i)] {
                    let what = Disturbance::LinkOutage { to: name(to), duration: ticks / 10 };
                    if from != to {
                        plan.push(Scheduled { tick: half, site: name(from), what });
                    }
                }
            }
        } else {
            for kind in (t.realm.kinds)() {
                plan.push(at(Disturbance::AssetDestruction { kind, count: 1_000, max_generation: None }));
            }
            for resource in t.realm.stocks {
                plan.push(at(Disturbance::StockLoss { resource: resource.to_string(), ppm: 1_000_000 }));
            }
        }
    }
    plan.sort_by_key(|d| d.tick);
    (plan, struck.map(name))
}

fn live(t: &Trial, cycles: i64, out: Option<&Path>) -> Outcome {
    let (mut spec, policies) = (t.realm.world)(t.sites, t.organisation, t.endowment, t.seed);
    let stages = t.realm.stages;
    let ticks = cycles * CYCLE;
    let (plan, struck) = weather(t, ticks);
    spec.hidden.disturbances = plan;
    let mut f = Federation::new(spec, policies, t.realm.product);
    let mut tenths = vec![vec![0; t.sites]];
    for i in 1..=10 {
        f.run(ticks * i / 10);
        tenths.push(f.goods());
    }
    let broken = crate::invariants::audit(&f.world);
    assert!(broken.is_empty(), "invariants violated: {broken:?}");
    let by_tenth: Vec<Vec<i64>> =
        tenths.windows(2).map(|w| w[1].iter().zip(&w[0]).map(|(a, b)| a - b).collect()).collect();
    let (spec, s) = (&*f.world.spec, &f.world.state);
    let mut o = Outcome {
        organisation: t.organisation.into(),
        sites: t.sites,
        endowment: t.endowment.into(),
        shock: t.shock.into(),
        seed: t.seed,
        struck,
        goods: f.goods().iter().sum(),
        goods_by_site: f.goods(),
        goods_by_tenth: by_tenth.iter().map(|x| x.iter().sum()).collect(),
        idle_sites: by_tenth[9].iter().filter(|n| **n == 0).count(),
        site_goods_by_tenth: by_tenth,
        stages_by_site: vec![vec![0; stages.len()]; t.sites],
        supplier_switches: f.switches,
        state_sha256: s.digest(),
        ..Default::default()
    };
    // Which site a machine was built at, from the journal alone.
    let mut birthplace: BTreeMap<u64, String> = BTreeMap::new();
    let mut jobs: BTreeMap<u64, (String, String)> = BTreeMap::new();
    for e in &f.entries {
        for x in &e.events {
            match (x, &e.command) {
                (Event::JobStarted { job, .. }, Command::Start { site, recipe, .. }) => {
                    jobs.insert(*job, (site.clone(), recipe.clone()));
                }
                (Event::JobCompleted { job, .. }, _) => {
                    let (site, recipe) = &jobs[job];
                    let i: usize = site[1..].parse().expect("site number");
                    let stage = |(_, recipes): &(&str, Vec<&str>)| {
                        recipes.contains(&recipe.as_str())
                            || recipes.is_empty() && matches!(spec.recipes[recipe].effect, Effect::Build { .. })
                    };
                    if let Some(k) = stages.iter().map(|(n, r)| (*n, r.to_vec())).position(|x| stage(&x)) {
                        o.stages_by_site[i][k] += 1;
                    }
                }
                (Event::AssetCreated { asset, job, .. }, _) => {
                    o.machines_built += 1;
                    birthplace.insert(*asset, jobs[job].0.clone());
                }
                _ => {}
            }
        }
        if let Command::Ship { legs } = &e.command {
            o.shipments += legs.len() as i64;
            o.swaps += i64::from(legs.len() == 2);
            for leg in legs {
                o.machines_shipped += leg.assets.len() as i64;
                o.cells_shipped += leg.resources.get(t.realm.carrier).copied().unwrap_or(0);
                let machines: i64 = leg.assets.iter().map(|a| s.assets.get(a).map_or(10_000, |a| a.mass_g)).sum();
                let kg = (spec.mass(&leg.resources) + machines + 999) / 1000;
                o.shipped_kg += kg;
                let road = spec.links.iter().find(|l| l.from == leg.from && l.to == leg.to).expect("road");
                o.haulage_energy += kg * road.energy_per_kg;
            }
        }
    }
    let working = || s.assets.iter().filter(|(_, a)| a.status == AssetStatus::Available);
    o.min_generation = working().map(|(_, a)| a.generation).min().unwrap_or(0);
    o.foreign_machines = working().filter(|(id, a)| birthplace.get(id).is_some_and(|b| *b != a.site)).count() as i64;
    for (site, x) in &s.sites {
        o.energy_used += x.energy_ledger.used;
        for (r, v) in &spec.sites[site].reserves {
            o.ore_drawn += v.amount + x.regenerated.get(r).unwrap_or(&0) - x.reserves[r];
        }
    }
    if let Some(dir) = out {
        let id = format!("{}-{}-{}-{}-{}", t.organisation, t.sites, t.endowment, t.shock, t.seed);
        export(&f.world, &f.entries, &dir.join(id)).expect("evidence is writable");
    }
    o
}

pub fn campaign(
    organisations: &[&str],
    sites: usize,
    endowment: &str,
    shocks: &[&str],
    seeds: &[u64],
    cycles: i64,
    out: Option<&Path>,
) -> Vec<Outcome> {
    campaign_in(&SHOPS, organisations, sites, endowment, shocks, seeds, cycles, out)
}

#[allow(clippy::too_many_arguments)]
pub fn campaign_in(
    realm: &Realm,
    organisations: &[&str],
    sites: usize,
    endowment: &str,
    shocks: &[&str],
    seeds: &[u64],
    cycles: i64,
    out: Option<&Path>,
) -> Vec<Outcome> {
    let mut trials = vec![];
    for seed in seeds {
        for shock in shocks {
            trials.extend(organisations.iter().map(|o| Trial {
                realm,
                organisation: o,
                sites,
                endowment,
                shock,
                seed: *seed,
            }));
        }
    }
    parallel(&trials, |t| live(t, cycles, out))
}
