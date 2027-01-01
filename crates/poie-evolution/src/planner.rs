// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Goal-driven planner. It is given target fleets, a service and thresholds;
//! which recipes to run, which tools to build and in what order is derived
//! from the public specification and the currently observed state.

use crate::kernel::{Asset, AssetStatus, Command, DesignStatus, Entry, State, World};
use crate::spec::{Amounts, Effect, RecipeSpec, WorldSpec};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What a planner may see: no future disturbances, no true design gains, no
/// end time of an ongoing condition, and health only to a tenth of nominal.
pub struct View {
    pub spec: Arc<WorldSpec>,
    pub state: State,
    /// Members of a federation see their own site and nothing else.
    only: Option<String>,
}

impl View {
    pub fn of(world: &World) -> View {
        let mut view = View { spec: world.spec.public().into(), state: world.state.clone(), only: None };
        view.blur();
        view
    }

    /// One site, its roads, and shipments it sends or expects.
    pub fn local(world: &World, site: &str, spec: Arc<WorldSpec>) -> View {
        let mut view = View { spec, state: local_state(&world.state, site), only: Some(site.into()) };
        view.blur();
        view
    }

    /// The part of the specification one member knows.
    pub fn local_spec(full: &WorldSpec, site: &str) -> WorldSpec {
        WorldSpec {
            schema: full.schema.clone(),
            name: full.name.clone(),
            epoch: full.epoch,
            resources: full.resources.clone(),
            kinds: full.kinds.clone(),
            recipes: full.recipes.clone(),
            sites: [(site.to_string(), full.sites[site].clone())].into(),
            links: full.links.iter().filter(|l| l.from == site || l.to == site).cloned().collect(),
            hidden: Default::default(),
        }
    }

    pub fn refresh(&mut self, world: &World) {
        self.state = match &self.only {
            None => world.state.clone(),
            Some(site) => local_state(&world.state, site),
        };
        self.blur();
    }

    fn blur(&mut self) {
        self.state.next_disturbance = 0;
        for c in self.state.sites.values_mut().flat_map(|s| &mut s.conditions) {
            c.until = 0;
        }
        for a in self.state.assets.values_mut() {
            let step = (self.spec.kinds[&a.kind].life / 10).max(1);
            a.health = a.health / step * step;
        }
    }
}

fn local_state(s: &State, site: &str) -> State {
    let trips: BTreeSet<u64> = if s.index.live() {
        s.index.trips(site)
    } else {
        s.shipments.iter().filter(|(_, x)| x.from == site || x.to == site).map(|(i, _)| *i).collect()
    };
    let shipments: BTreeMap<_, _> = trips.into_iter().map(|i| (i, s.shipments[&i].clone())).collect();
    let carried = shipments.values().flat_map(|x| &x.assets).map(|i| (*i, s.assets[i].clone()));
    State {
        tick: s.tick,
        next_id: 0,
        next_disturbance: 0,
        sites: [(site.to_string(), s.sites[site].clone())].into(),
        assets: s.assets_at(site).map(|(i, a)| (i, a.clone())).chain(carried).collect(),
        jobs: s.jobs_at(site).map(|(i, j)| (i, j.clone())).collect(),
        shipments,
        designs: s.designs.clone(),
        mass: Default::default(),
        orders: s.orders.iter().filter(|(_, o)| o.site == site).map(|(i, o)| (*i, o.clone())).collect(),
        index: Default::default(),
    }
}

/// What a member of a federation is told by its neighbours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Market {
    /// Cheapest delivered unit cost quoted per resource, in the unit of
    /// `derivation_costs`; for a machine kind any quote means it is on offer.
    pub quotes: Amounts,
    /// Pieces and machines neighbours have asked this site for.
    pub orders: Amounts,
    /// The machine kinds among them, longest waiting first.
    pub queue: Vec<String>,
}

/// Smallest amount of a by-product worth offering.
const LOAD: i64 = 20;
/// Unit costs above this are no offer: nobody up the chain can deliver.
const PROHIBITIVE: i64 = 1_000_000_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Policy {
    pub site: String,
    /// Commissioned assets to keep per kind.
    pub fleet: Amounts,
    pub service: String,
    pub batches_per_cycle: i64,
    pub cycle: i64,
    /// Cycles elapsed before this service was contracted.
    #[serde(default)]
    pub since: i64,
    pub buffers: Amounts,
    /// Repair below this percentage of nominal life; 0 disables repair.
    pub repair_pct: i64,
    /// Replace once maximum health is below this percentage; 0 disables renewal.
    pub renew_pct: i64,
    /// Keep the service from consuming the materials needed to rebuild any one
    /// machine: some machines are needed to make their own ingredients.
    #[serde(default)]
    pub protect_kit: bool,
    /// Run several batches of one material at once when one is not enough, and
    /// keep machines that are due for repair out of ordinary production: under
    /// full load they would otherwise never be free to be repaired.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parallel: bool,
    /// Count a built machine as usable only if it can also be commissioned
    /// when proving that service is lost for good. Both proofs are sound;
    /// this one comes sooner. Off for the worlds scored before Round 51,
    /// whose published results it would move.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exact_commissioning: bool,
    /// A site that lives on fuel keeps its fuel buffer, and the last quarter
    /// of its energy store, out of the reach of its own service: sold to the
    /// last drop it could never start again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hold_back: bool,
    /// Validated design to use when building a kind.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub standard: BTreeMap<String, String>,
    /// Design being developed: research, prototype, validation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<Project>,
    /// Longest wait before looking at the world again, in ticks.
    pub poll: i64,
    /// Present for members of a federation.
    #[serde(skip)]
    pub market: Option<Market>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub kind: String,
    pub levels: Amounts,
    pub parent: Option<String>,
}

struct Pass<'a> {
    world: &'a mut World,
    view: &'a mut View,
    entries: &'a mut Vec<Entry>,
    site: String,
    reserved: Amounts,
    reserved_energy: i64,
    /// Goals already expanded in this pass, so recursion terminates.
    open: BTreeSet<String>,
    started: bool,
    parallel: bool,
    repair_pct: i64,
    standard: BTreeMap<String, String>,
    project: Option<Project>,
    market: Option<Market>,
    /// What this site would rather buy, or cannot make.
    needs: Amounts,
}

pub fn act(world: &mut World, policy: &Policy, entries: &mut Vec<Entry>) {
    plan(world, View::of(world), policy, entries);
}

/// Act for one member of a federation; returns its needs and its quotes.
pub fn act_locally(world: &mut World, view: View, policy: &Policy, entries: &mut Vec<Entry>) -> (Amounts, Amounts) {
    plan(world, view, policy, entries)
}

fn plan(world: &mut World, mut view: View, policy: &Policy, entries: &mut Vec<Entry>) -> (Amounts, Amounts) {
    // Every iteration but the last starts a job, and tools are finite.
    loop {
        let mut pass = Pass {
            world,
            view: &mut view,
            entries,
            site: policy.site.clone(),
            reserved: Amounts::new(),
            reserved_energy: 0,
            open: BTreeSet::new(),
            started: false,
            parallel: policy.parallel,
            repair_pct: policy.repair_pct,
            standard: policy.standard.clone(),
            project: policy.project.clone(),
            market: policy.market.clone(),
            needs: Amounts::new(),
        };
        pass.run(policy);
        if !pass.started {
            return if pass.market.is_some() { (pass.quote_needs(), pass.quote(policy)) } else { Default::default() };
        }
    }
}

impl Pass<'_> {
    fn run(&mut self, p: &Policy) {
        let mine: Vec<(u64, Asset)> =
            self.view.state.assets.iter().filter(|(_, a)| a.site == p.site).map(|(i, a)| (*i, a.clone())).collect();
        let idle = |v: &View, id: u64| v.state.load(id) == 0;

        for (id, a) in &mine {
            let ready = match &a.design {
                None => true,
                Some(d) => self.view.state.designs[d].status == DesignStatus::Validated,
            };
            if a.status == AssetStatus::Uncommissioned && ready && idle(self.view, *id) {
                self.on_asset(|e, k| matches!(e, Effect::Commission { kind } if kind == k), &a.kind, *id);
            }
        }

        if self.market.is_some() {
            self.discharge();
        } else {
            self.refuel();
        }
        let due = (self.view.state.tick / p.cycle + 1 - p.since) * p.batches_per_cycle;
        let running =
            self.view.state.jobs.values().filter(|j| j.site == p.site && j.recipe == p.service).count() as i64;
        let burn = self.recipe_that(|r| r.releases > 0 && matches!(r.effect, Effect::Transform));
        let burn = burn.filter(|_| p.hold_back && self.market.is_none());
        let starved = burn.is_some() && self.store_pct() < 25;
        if self.delivered(p) + running < due && !self.endangered(p, &mine) && !starved {
            let mut kit = if p.protect_kit { self.rebuild_kit(p) } else { Amounts::new() };
            for fuel in burn.iter().flat_map(|id| self.view.spec.recipes[id].inputs.keys()) {
                *kit.entry(fuel.clone()).or_default() += p.buffers.get(fuel).copied().unwrap_or(0);
            }
            for (r, n) in &kit {
                *self.reserved.entry(r.clone()).or_default() += n;
            }
            self.want(&p.service, None);
            for (r, n) in &kit {
                *self.reserved.get_mut(r).expect("reserved above") -= n;
            }
        }

        let renewable = |k: &str, a: &Asset, v: &View| a.max_health * 100 >= v.spec.kinds[k].life * p.renew_pct;
        let mut sound: BTreeMap<&str, i64> = BTreeMap::new();
        for (_, a) in &mine {
            let usable = a.status != AssetStatus::Failed || (p.repair_pct > 0 && renewable(&a.kind, a, self.view));
            if usable && renewable(&a.kind, a, self.view) {
                *sound.entry(&a.kind).or_default() += 1;
            }
        }
        // Scarcest maintenance first: a failed or nearly worn asset outranks others.
        let mut worn: Vec<&(u64, Asset)> = mine
            .iter()
            .filter(|(id, a)| {
                let life = self.view.spec.kinds[&a.kind].life;
                matches!(a.status, AssetStatus::Available | AssetStatus::Failed)
                    && a.health * 100 < life * p.repair_pct
                    && idle(self.view, *id)
                    && (renewable(&a.kind, a, self.view) || sound.get(a.kind.as_str()).copied().unwrap_or(0) == 0)
            })
            .collect();
        worn.sort_by_key(|(id, a)| (a.health * 100 / self.view.spec.kinds[&a.kind].life, *id));
        for (id, a) in worn {
            self.on_asset(|e, k| matches!(e, Effect::Repair { kind, .. } if kind == k), &a.kind, *id);
        }

        if p.renew_pct > 0 {
            for (kind, n) in &p.fleet {
                let building = self.building(kind);
                let have = sound.get(kind.as_str()).copied().unwrap_or(0) + building;
                // Short of energy, a spare can wait; the only machine cannot.
                if have < *n && !(starved && have > 0) && !self.buy_machine(kind, n - have) {
                    self.build(kind);
                }
            }
            let orders = self.ordered(|spec, k| spec.kinds.contains_key(k));
            for kind in self.market.iter().flat_map(|m| m.queue.clone()).collect::<Vec<_>>() {
                let n = orders.get(&kind).copied().unwrap_or(0);
                let own = p.fleet.get(&kind).copied().unwrap_or(0);
                // A few at a time: finished machines take floor space too.
                if sound.get(kind.as_str()).copied().unwrap_or(0) + self.building(&kind) < own + n.min(2) {
                    self.build(&kind);
                }
            }
        }
        if !starved {
            self.develop();
        }
        for (id, a) in &mine {
            let spent = !renewable(&a.kind, a, self.view);
            let spare =
                sound.get(a.kind.as_str()).copied().unwrap_or(0) >= p.fleet.get(&a.kind).copied().unwrap_or(0).max(1);
            // A dead machine beyond repair only blocks its replacement.
            let dead = self.market.is_some() && a.status == AssetStatus::Failed;
            if spent && (spare || dead) && idle(self.view, *id) && a.status != AssetStatus::Uncommissioned {
                self.on_asset(|e, k| matches!(e, Effect::Scrap { kind } if kind == k), &a.kind, *id);
            }
        }
        let kit = if p.protect_kit { self.rebuild_kit(p) } else { Amounts::new() };
        let mut targets = p.buffers.clone();
        for (r, n) in self.ordered(|spec, r| spec.resources.contains_key(r)) {
            *targets.entry(r).or_default() += n;
        }
        // A site that lives on fuel and is nearly out of energy makes fuel only.
        let fuel = self.recipe_that(|r| r.releases > 0 && matches!(r.effect, Effect::Transform));
        let fuel = fuel.filter(|_| self.market.is_none() && self.store_pct() < 25);
        let fuel = fuel.map(|id| self.view.spec.recipes[&id].inputs.clone());
        for (r, n) in &targets {
            if fuel.as_ref().is_some_and(|f| !f.contains_key(r)) {
                continue;
            }
            let n = &(n + kit.get(r).copied().unwrap_or(0));
            let have = self.available(r, 0);
            if have < *n && !self.incoming(r, n - have) {
                // What is sold must not eat what this site needs to rebuild.
                let guard = self.market.is_some() && !kit.contains_key(r);
                for (k, n) in kit.iter().filter(|_| guard) {
                    *self.reserved.entry(k.clone()).or_default() += n;
                }
                self.produce(r, n - have);
                for (k, n) in kit.iter().filter(|_| guard) {
                    *self.reserved.get_mut(k).expect("reserved above") -= n;
                }
            }
        }
    }

    fn ordered(&self, which: impl Fn(&WorldSpec, &str) -> bool) -> Amounts {
        let orders = self.market.iter().flat_map(|m| &m.orders);
        orders.filter(|(r, n)| **n > 0 && which(&self.view.spec, r)).map(|(r, n)| (r.clone(), *n)).collect()
    }

    fn store_pct(&self) -> i64 {
        self.view.state.sites[&self.site].energy * 100 / self.view.spec.sites[&self.site].energy_store.max(1)
    }

    /// Empty bought energy carriers into a store that runs low, and order the
    /// next two loads while there is still something to run on.
    fn discharge(&mut self) {
        let Some(id) = self.recipe_that(|r| r.releases > 0) else { return };
        if self.store_pct() < 50 {
            let inputs = self.view.spec.recipes[&id].inputs.clone();
            for (carrier, n) in &inputs {
                let lacking = 2 * n - self.available(carrier, 0) - self.travelling(carrier);
                let offered = self.market.as_ref().is_some_and(|m| m.quotes.contains_key(carrier));
                if lacking > 0 && offered {
                    self.needs.insert(carrier.clone(), lacking);
                }
            }
            if inputs.iter().all(|(carrier, n)| self.available(carrier, 0) >= *n) {
                self.want(&id, None);
            }
        }
    }

    /// A site that lives on fuel burns some whenever what it holds, and what
    /// is already burning, would leave the store under half.
    fn refuel(&mut self) {
        let Some(id) = self.recipe_that(|r| r.releases > 0 && matches!(r.effect, Effect::Transform)) else { return };
        let burning = self.view.state.jobs.values().filter(|j| j.site == self.site && j.recipe == id).count() as i64;
        let coming = self.view.state.sites[&self.site].energy + burning * self.view.spec.recipes[&id].releases;
        if coming * 2 < self.view.spec.sites[&self.site].energy_store {
            self.want(&id, None);
        }
    }

    /// Whether a recipe stores energy in a carrier.
    /// Refining a carrier out of another, as distilling does, is not charging.
    fn charges(&self, r: &RecipeSpec) -> bool {
        let spent = self.view.spec.stored(&r.inputs) + self.view.spec.stored(&r.extracts);
        spent == 0 && self.view.spec.stored(&r.outputs) > 0
    }

    /// Whether the site has a working tool for every use of a recipe.
    fn equipped(&self, r: &RecipeSpec) -> bool {
        r.uses.iter().all(|u| self.machines_for(u).next().is_some())
    }

    fn machines_for<'s>(&'s self, u: &'s crate::spec::Use) -> impl Iterator<Item = u64> + 's {
        let able = |a: &Asset| {
            a.site == self.site
                && a.status == AssetStatus::Available
                && a.precision >= u.min_precision
                && self.view.spec.kinds[&a.kind].capabilities.contains(&u.capability)
        };
        self.view.state.assets.iter().filter(move |(_, a)| able(a)).map(|(id, _)| *id)
    }

    /// Record a machine to be bought if it is on offer and cannot be built here.
    fn buy_machine(&mut self, kind: &str, n: i64) -> bool {
        let Some(m) = &self.market else { return false };
        let is_build = |r: &RecipeSpec| matches!(&r.effect, Effect::Build { kind: k } if k == kind);
        let builder = self.authorized().any(|(_, r)| is_build(r) && self.equipped(r));
        if builder || !m.quotes.contains_key(kind) {
            return false;
        }
        let wanted = self.needs.entry(kind.into()).or_default();
        *wanted = (*wanted).max(n);
        true
    }

    /// Relative cost of a batch: energy, dearer when the store runs low, plus
    /// machine time, dearer when the machines are busy.
    fn effort(&self, r: &RecipeSpec) -> i64 {
        if self.market.is_none() {
            return (r.energy + 1) * 1000;
        }
        let mut strain = 100;
        for u in &r.uses {
            let machines: Vec<u64> = self.machines_for(u).collect();
            let busy = machines.iter().filter(|id| self.view.state.load(**id) > 0).count() as i64;
            strain = strain.max(match machines.len() as i64 {
                0 => 2_000,
                n => 100 + 200 * busy / n,
            });
        }
        let scarcity = 100 + 3 * (100 - self.store_pct()).max(0);
        (r.energy * scarcity / 100 + 10 * r.duration * strain / 100 + 1) * 1000
    }

    fn quote_needs(&self) -> Amounts {
        self.needs.iter().filter(|(_, n)| **n > 0).map(|(r, n)| (r.clone(), *n)).collect()
    }

    /// Unit costs at which this site offers what it can make or has to spare.
    fn quote(&self, p: &Policy) -> Amounts {
        let recipes = self.producers();
        let unit = self.derivation_costs(&recipes);
        let mut quotes = Amounts::new();
        for (_, r) in recipes.iter().filter(|(_, r)| self.equipped(r)) {
            for (o, n) in r.outputs.iter().filter(|(o, _)| self.is_purpose(r, o)) {
                let Some(cost) = self.batch_cost(r, &unit).map(|c| c / n + 1).filter(|c| *c < PROHIBITIVE) else {
                    continue;
                };
                let best = quotes.entry(o.clone()).or_insert(cost);
                *best = (*best).min(cost);
            }
        }
        // By-products nobody makes on purpose are offered once there is a load.
        let on_purpose = |o: &String| {
            let makes = |r: &RecipeSpec| !r.exports && r.releases == 0 && r.outputs.contains_key(o);
            self.view
                .spec
                .recipes
                .values()
                .any(|r| matches!(r.effect, Effect::Transform) && makes(r) && self.is_purpose(r, o))
        };
        for r in self.view.spec.resources.keys() {
            if !on_purpose(r) && self.spare(p, r) >= LOAD {
                quotes.insert(r.clone(), 1000);
            }
        }
        for (_, r) in self.authorized() {
            if let Effect::Build { kind } = &r.effect {
                if self.equipped(r) {
                    quotes.insert(kind.clone(), 1);
                }
            }
        }
        quotes
    }

    /// Stock beyond what this site keeps for itself.
    fn spare(&self, p: &Policy, resource: &str) -> i64 {
        spare(self.view, p, resource, &self.rebuild_kit(p))
    }

    /// Recipes this site can use to make material on purpose.
    fn producers(&self) -> Vec<(&String, &RecipeSpec)> {
        self.authorized()
            .filter(|(_, r)| matches!(r.effect, Effect::Transform) && !r.exports)
            .filter(|(_, r)| {
                let reserves = &self.view.state.sites[&self.site].reserves;
                r.extracts.iter().all(|(e, n)| reserves.get(e).copied().unwrap_or(0) >= *n)
            })
            // Discharging makes energy, not empty cells; charging needs plenty.
            .filter(|(_, r)| self.market.is_none() || r.releases == 0 && (!self.charges(r) || self.store_pct() > 60))
            .collect()
    }

    /// Advance the current project by its next unpaid step.
    fn develop(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let state = &self.view.state;
        let is = |e: &Effect, k: &str| matches!(e, Effect::Research { kind } if kind == k);
        let Some(design) = state.designs.get(&p.name) else {
            return self.on_kind(is, &p.kind, None);
        };
        let busy = state.jobs.values().any(|j| j.design.as_ref() == Some(&p.name));
        if design.status == DesignStatus::Validated || busy {
            return;
        }
        let prototype = state.assets.iter().find(|(_, a)| a.design.as_ref() == Some(&p.name)).map(|(id, _)| *id);
        match prototype {
            None => {
                let usual = self.standard.insert(p.kind.clone(), p.name.clone());
                self.build(&p.kind);
                match usual {
                    Some(d) => drop(self.standard.insert(p.kind.clone(), d)),
                    None => drop(self.standard.remove(&p.kind)),
                }
            }
            Some(id) if state.load(id) == 0 => {
                self.on_kind(|e, k| matches!(e, Effect::Validate { kind } if kind == k), &p.kind, Some(id))
            }
            Some(_) => {}
        }
    }

    fn on_kind(&mut self, is: impl Fn(&Effect, &str) -> bool, kind: &str, asset: Option<u64>) {
        if let Some(id) = self.recipe_that(|r| is(&r.effect, kind)) {
            self.want(&id, asset);
        }
    }

    fn rebuild_kit(&self, p: &Policy) -> Amounts {
        kit_with(self.view, p, &self.standard)
    }

    fn delivered(&self, p: &Policy) -> i64 {
        let r = &self.view.spec.recipes[&p.service];
        let (res, n) = r.outputs.iter().next().expect("service delivers something");
        self.view.state.sites[&p.site].exported.get(res).copied().unwrap_or(0) / n
    }

    fn building(&self, kind: &str) -> i64 {
        let s = &self.view.state;
        let built = s
            .jobs
            .values()
            .filter(|j| j.site == self.site)
            .filter(|j| matches!(&self.view.spec.recipes[&j.recipe].effect, Effect::Build { kind: k } if k == kind))
            .count() as i64;
        let shipped = s.shipments.values().filter(|x| x.to == self.site).flat_map(|x| &x.assets);
        built + shipped.filter(|a| s.assets[a].kind == kind).count() as i64
    }

    /// Whether running jobs already cover a shortage.
    fn incoming(&self, resource: &str, lacking: i64) -> bool {
        if self.parallel {
            let jobs = self.view.state.jobs.values().filter(|j| j.site == self.site);
            let recipes = jobs.map(|j| &self.view.spec.recipes[&j.recipe]).filter(|r| !r.exports);
            let made: i64 = recipes.filter_map(|r| r.outputs.get(resource)).sum();
            return made + self.travelling(resource) >= lacking;
        }
        self.view.state.jobs.values().any(|j| {
            let r = &self.view.spec.recipes[&j.recipe];
            j.site == self.site && r.outputs.contains_key(resource) && matches!(r.effect, Effect::Transform)
        })
    }

    fn travelling(&self, resource: &str) -> i64 {
        let inbound = self.view.state.shipments.values().filter(|x| x.to == self.site);
        inbound.filter_map(|x| x.lots.get(resource)).flatten().map(|l| l.qty).sum()
    }

    fn available(&self, resource: &str, grade: i64) -> i64 {
        self.view.state.stock(&self.site, resource, grade) - self.reserved.get(resource).copied().unwrap_or(0)
    }

    fn authorized(&self) -> impl Iterator<Item = (&String, &RecipeSpec)> {
        let spec = &self.view.spec;
        spec.sites[&self.site].authorized.iter().map(|r| (r, &spec.recipes[r]))
    }

    fn recipe_that(&self, is: impl Fn(&RecipeSpec) -> bool) -> Option<String> {
        self.authorized().find(|(_, r)| is(r)).map(|(id, _)| id.clone())
    }

    fn on_asset(&mut self, is: impl Fn(&Effect, &str) -> bool, kind: &str, asset: u64) {
        if let Some(id) = self.recipe_that(|r| is(&r.effect, kind)) {
            self.want(&id, Some(asset));
        }
    }

    fn build(&mut self, kind: &str) {
        if self.buy_machine(kind, 1) {
            return;
        }
        if let Some(id) = self.recipe_that(|r| matches!(&r.effect, Effect::Build { kind: k } if k == kind)) {
            self.want(&id, None);
        }
    }

    /// Choose the producer with the least derivation cost.
    fn produce(&mut self, resource: &str, lacking: i64) {
        let recipes = self.producers();
        let costs = self.derivation_costs(&recipes);
        let choice = recipes
            .iter()
            .filter(|(_, r)| r.outputs.contains_key(resource) && self.is_purpose(r, resource))
            .filter_map(|(id, r)| Some((self.batch_cost(r, &costs)? / r.outputs[resource], id)))
            .min()
            .map(|(cost, id)| (cost, (*id).clone()));
        let quote = self.market.as_ref().and_then(|m| m.quotes.get(resource)).copied();
        if quote.is_some_and(|q| choice.as_ref().is_none_or(|(own, _)| q < *own)) {
            let missing = (lacking - self.travelling(resource)).max(0);
            *self.needs.entry(resource.into()).or_default() += missing;
            return;
        }
        if let Some((_, id)) = choice {
            self.want(&id, None);
        }
    }

    /// Energy to run one batch from what is in stock now; `None` if some input
    /// has no derivation at all.
    fn batch_cost(&self, r: &RecipeSpec, unit: &BTreeMap<String, i64>) -> Option<i64> {
        Self::total(self.effort(r), &self.shortfall(r), unit)
    }

    /// What one batch lacks now.
    fn shortfall<'r>(&self, r: &'r RecipeSpec) -> Vec<(&'r String, i64)> {
        let short = |(i, n): (&'r String, &i64)| (i, n - self.available(i, r.min_grade).clamp(0, *n));
        r.inputs.iter().map(short).filter(|(_, n)| *n > 0).collect()
    }

    fn total(effort: i64, short: &[(&String, i64)], unit: &BTreeMap<String, i64>) -> Option<i64> {
        short.iter().try_fold(effort, |sum, (i, n)| Some(sum + n * unit.get(*i)?))
    }

    /// Least fixed point of unit costs over the production hypergraph. Costs
    /// are positive, so a resource can never be justified by itself.
    fn derivation_costs(&self, recipes: &[(&String, &RecipeSpec)]) -> BTreeMap<String, i64> {
        let mut unit: BTreeMap<String, i64> = self.market.iter().flat_map(|m| m.quotes.clone()).collect();
        let steps: Vec<_> = recipes
            .iter()
            .map(|(_, r)| {
                let made: Vec<_> = r.outputs.iter().filter(|(o, _)| self.is_purpose(r, o)).collect();
                (self.effort(r), self.shortfall(r), made)
            })
            .collect();
        loop {
            let mut changed = false;
            for (effort, short, made) in &steps {
                let Some(batch) = Self::total(*effort, short, &unit) else { continue };
                for (o, n) in made {
                    let cost = batch / *n + 1;
                    if unit.get(*o).is_none_or(|c| cost < *c) {
                        unit.insert((*o).clone(), cost);
                        changed = true;
                    }
                }
            }
            if !changed {
                return unit;
            }
        }
    }

    /// Survival before output: some kind is down to its last machine, or has
    /// none left that is worth repairing.
    fn endangered(&self, p: &Policy, mine: &[(u64, Asset)]) -> bool {
        self.parallel
            && p.fleet.iter().any(|(kind, n)| {
                let life = self.view.spec.kinds[kind].life;
                let of_kind = || mine.iter().map(|(_, a)| a).filter(|a| a.kind == *kind);
                let working = of_kind().filter(|a| a.status == AssetStatus::Available).count() as i64;
                working < 2.min(*n) || !of_kind().any(|a| a.max_health * 100 >= life * p.renew_pct)
            })
    }

    /// Whether running a recipe for this output makes sense, or whether it is
    /// only a by-product.
    fn is_purpose(&self, r: &RecipeSpec, output: &str) -> bool {
        let mass = |o: &str| self.view.spec.resources[o].mass_g * r.outputs[o];
        !self.parallel || 2 * mass(output) >= r.outputs.keys().map(|o| mass(o)).sum::<i64>()
    }

    /// Whether a machine is due for a repair that could start as soon as the
    /// machine is idle. Without parts or a second tool it had better work on.
    fn awaits_repair(&self, id: u64, a: &Asset) -> bool {
        let due = self.view.spec.kinds[&a.kind].life * self.repair_pct;
        if !self.parallel || a.health * 100 >= due || a.max_health * 100 < due {
            return false;
        }
        let repair = |e: &Effect| matches!(e, Effect::Repair { kind, .. } if *kind == a.kind);
        let Some((_, r)) = self.authorized().find(|(_, r)| repair(&r.effect)) else { return false };
        let other = |u: &crate::spec::Use| {
            self.view.state.assets.iter().any(|(i, b)| {
                *i != id
                    && b.site == self.site
                    && b.status == AssetStatus::Available
                    && b.precision >= u.min_precision
                    && self.view.spec.kinds[&b.kind].capabilities.contains(&u.capability)
            })
        };
        r.inputs.iter().all(|(i, n)| self.view.state.stock(&self.site, i, r.min_grade) >= *n)
            && r.uses.iter().all(other)
    }

    /// The last two machines able to mend others are spared for that once they
    /// are worn: without them nothing at this site can be repaired again.
    fn indispensable(&self, a: &Asset) -> bool {
        let spec = &self.view.spec;
        let mends = |r: &RecipeSpec| {
            matches!(r.effect, Effect::Repair { .. })
                && r.uses.iter().any(|u| spec.kinds[&a.kind].capabilities.contains(&u.capability))
        };
        let peers = || {
            let all = self.view.state.assets.values();
            all.filter(|b| b.site == self.site && b.kind == a.kind && b.status == AssetStatus::Available).count()
        };
        self.market.is_some()
            && a.health * 100 < spec.kinds[&a.kind].life * self.repair_pct
            && peers() <= 2
            && self.authorized().any(|(_, r)| mends(r))
    }

    /// Start a recipe now, or work towards what it is missing.
    fn want(&mut self, recipe: &str, target: Option<u64>) {
        if !self.open.insert(format!("{recipe}/{target:?}")) {
            return;
        }
        let mut r = self.view.spec.recipes[recipe].clone();
        let mut design = None;
        if let Effect::Build { kind } = &r.effect {
            design = self.standard.get(kind).cloned();
            if let Some(d) = &design {
                for (res, n) in self.view.spec.added_inputs(kind, &self.view.state.designs[d].levels) {
                    *r.inputs.entry(res).or_default() += n;
                }
            }
        }
        // Burning fuel in a machine is never put off, neither for a repair nor
        // for energy set aside for another job: both need what it releases.
        // This holds for members of a federation only: cells discharge without
        // a machine, and the single plants of rounds 51 and 52 keep their rule.
        let burns = self.market.is_some() && r.releases > 0 && !r.uses.is_empty();
        let production = matches!(r.effect, Effect::Transform) && !burns;
        let mut ready = true;
        let mut tools: Vec<u64> = vec![];
        for u in &r.uses {
            let capable: Vec<(u64, i64, bool)> = self
                .view
                .state
                .assets
                .iter()
                .filter(|(id, a)| {
                    Some(**id) != target
                        && !tools.contains(id)
                        && a.site == self.site
                        && a.status == AssetStatus::Available
                        && a.precision >= u.min_precision
                        && self.view.spec.kinds[&a.kind].capabilities.contains(&u.capability)
                })
                .map(|(id, a)| {
                    let free = self.view.state.load(*id) < self.view.spec.kinds[&a.kind].slots;
                    (*id, a.health, free && !(production && (self.awaits_repair(*id, a) || self.indispensable(a))))
                })
                .collect();
            if capable.is_empty() {
                ready = false;
                self.acquire(&u.capability);
            } else if let Some((id, ..)) = capable.iter().filter(|c| c.2).max_by_key(|c| (c.1, std::cmp::Reverse(c.0)))
            {
                tools.push(*id);
            } else {
                ready = false;
            }
        }
        let mut short = vec![];
        for (res, n) in &r.inputs {
            let have = self.available(res, r.min_grade).max(0);
            *self.reserved.entry(res.clone()).or_default() += have.min(*n);
            if have < *n {
                short.push((res.clone(), n - have));
            }
        }
        ready &= short.is_empty();
        for (res, lacking) in short {
            if !self.incoming(&res, lacking) {
                self.produce(&res, lacking);
            }
        }
        let energy = self.view.state.sites[&self.site].energy - self.reserved_energy;
        ready &= energy >= r.energy || burns && r.energy == 0;
        if !ready {
            self.reserved_energy += r.energy;
            return;
        }
        let (site, recipe) = (self.site.clone(), recipe.to_string());
        let command = match (&r.effect, self.project.clone()) {
            (Effect::Research { .. }, Some(p)) => {
                Command::Research { site, recipe, tools, design: p.name, levels: p.levels, parent: p.parent }
            }
            _ => Command::Start { site, recipe, tools, target, design },
        };
        // A refusal (space, exhausted reserve) is information, not an error.
        if let Ok(entry) = self.world.apply(command) {
            self.entries.push(entry);
            self.view.refresh(self.world);
            self.started = true;
            for (res, n) in &r.inputs {
                *self.reserved.get_mut(res).expect("reserved above") -= n;
            }
        }
    }

    /// No commissioned asset offers a capability: revive one, or build one.
    fn acquire(&mut self, capability: &str) {
        let spec = &self.view.spec;
        let kinds: Vec<String> =
            spec.kinds.iter().filter(|(_, k)| k.capabilities.contains(capability)).map(|(id, _)| id.clone()).collect();
        for kind in kinds {
            let failed = self.view.state.assets.iter().find(|(id, a)| {
                a.kind == kind
                    && a.site == self.site
                    && a.status == AssetStatus::Failed
                    && self.view.state.load(**id) == 0
            });
            if let Some(id) = failed.map(|(id, _)| *id) {
                self.on_asset(|e, k| matches!(e, Effect::Repair { kind, .. } if kind == k), &kind, id);
            }
            let coming = self.building(&kind) > 0
                || self
                    .view
                    .state
                    .assets
                    .values()
                    .any(|a| a.kind == kind && a.site == self.site && a.status == AssetStatus::Uncommissioned);
            if !coming {
                self.build(&kind);
            }
        }
    }
}

pub fn kit(view: &View, p: &Policy) -> Amounts {
    kit_with(view, p, &p.standard)
}

/// Largest single build requirement per resource over the target fleet.
fn kit_with(view: &View, p: &Policy, standard: &BTreeMap<String, String>) -> Amounts {
    let mut kit = Amounts::new();
    for id in &view.spec.sites[&p.site].authorized {
        let r = &view.spec.recipes[id];
        let Effect::Build { kind } = &r.effect else { continue };
        if p.fleet.contains_key(kind) {
            let mut inputs = r.inputs.clone();
            if let Some(d) = standard.get(kind) {
                for (res, n) in view.spec.added_inputs(kind, &view.state.designs[d].levels) {
                    *inputs.entry(res).or_default() += n;
                }
            }
            for (res, n) in &inputs {
                let most = kit.entry(res.clone()).or_default();
                *most = (*most).max(*n);
            }
        }
    }
    kit
}

/// Stock beyond a site's own buffers and rebuild kit.
pub fn spare(view: &View, p: &Policy, resource: &str, kit: &Amounts) -> i64 {
    let own = p.buffers.get(resource).copied().unwrap_or(0) + kit.get(resource).copied().unwrap_or(0);
    (view.state.stock(&p.site, resource, 0) - own).max(0)
}

/// Sound over-approximation of everything a site could still ever do: it
/// ignores quantities, time and capacity but never forgets an option. If the
/// recipe is absent from the result, no plan whatsoever can run it again.
pub fn still_possible(world: &World, site: &str) -> BTreeSet<String> {
    possible_with(world, site, false)
}

/// As [`still_possible`]; with `exact`, a machine that is built but not
/// commissioned works only once its commissioning is itself possible.
pub fn possible_with(world: &World, site: &str, exact: bool) -> BTreeSet<String> {
    let (spec, s) = (&*world.spec, &world.state);
    let limits = &spec.sites[site];
    // Best grade obtainable per resource, best precision per kind.
    let mut stock: BTreeMap<&str, i64> = BTreeMap::new();
    let mut fleet: BTreeMap<&str, i64> = BTreeMap::new();
    // Machines built but not commissioned: they cannot work yet.
    let mut raw: BTreeMap<&str, i64> = BTreeMap::new();
    for (r, lots) in &s.sites[site].lots {
        stock.insert(r, lots.iter().map(|l| l.grade).max().unwrap_or(0));
    }
    for j in s.jobs.values().filter(|j| j.site == site) {
        let r = &spec.recipes[&j.recipe];
        for o in r.outputs.keys() {
            stock.insert(o, 1000);
        }
        match &r.effect {
            Effect::Build { kind } if exact => drop(raw.insert(kind, 1000)),
            Effect::Commission { kind } if exact => drop(fleet.insert(kind, 1000)),
            Effect::Build { kind } => drop(fleet.insert(kind, 1000)),
            _ => {}
        }
    }
    let mut broken: BTreeSet<&str> = BTreeSet::new();
    for a in s.assets.values().filter(|a| a.site == site) {
        if a.status == AssetStatus::Failed {
            broken.insert(&a.kind);
        } else if exact && a.status == AssetStatus::Uncommissioned {
            let best = raw.entry(&a.kind).or_insert(0);
            *best = (*best).max(a.precision);
        } else {
            let best = fleet.entry(&a.kind).or_insert(0);
            *best = (*best).max(a.precision);
        }
    }
    let mut possible: BTreeSet<String> = BTreeSet::new();
    loop {
        let before = (possible.len(), stock.clone(), fleet.clone(), raw.clone());
        let burns = possible.iter().any(|id| spec.recipes[id].releases > 0);
        let powered = s.sites[site].energy > 0
            || burns
            || fleet.keys().any(|k| spec.kinds[*k].generates > 0) && limits.energy_inflow > 0;
        for id in &limits.authorized {
            let r = &spec.recipes[id];
            let made = |res: &str| {
                spec.recipes
                    .iter()
                    .any(|(other, q)| possible.contains(other) && q.outputs.contains_key(res) && !q.exports)
                    || s.jobs.values().any(|j| j.site == site && spec.recipes[&j.recipe].outputs.contains_key(res))
            };
            let inputs = r.inputs.iter().all(|(res, n)| {
                stock.get(res.as_str()).is_some_and(|g| *g >= r.min_grade) && (made(res) || s.stock(site, res, 0) >= *n)
            });
            let extracts = r.extracts.iter().all(|(res, n)| {
                let renews = limits.reserves.get(res).is_some_and(|v| v.regen > 0 && v.capacity >= *n);
                renews || s.sites[site].reserves.get(res).copied().unwrap_or(0) >= *n
            });
            let tool = |u: &crate::spec::Use| {
                let able = fleet.iter().filter(|(k, _)| spec.kinds[**k].capabilities.contains(&u.capability));
                able.map(|(_, p)| *p).max().filter(|p| *p >= u.min_precision)
            };
            let tools: Option<Vec<i64>> = r.uses.iter().map(tool).collect();
            let target = match &r.effect {
                Effect::Commission { kind } if exact => raw.contains_key(kind.as_str()),
                e => e.target_kind().is_none_or(|k| fleet.contains_key(k) || broken.contains(k) || raw.contains_key(k)),
            };
            let Some(tools) = tools.filter(|_| inputs && extracts && target && (powered || r.energy == 0)) else {
                continue;
            };
            possible.insert(id.clone());
            let bound = tools.iter().zip(&r.uses).filter(|(_, u)| u.sets_grade).map(|(p, _)| *p);
            let bound = bound.chain(r.inputs.keys().map(|i| stock[i.as_str()])).min().unwrap_or(1000);
            let grade = (bound + r.grade_delta).clamp(0, r.max_grade);
            for o in r.outputs.keys().filter(|_| !r.exports) {
                let best = stock.entry(o).or_insert(0);
                *best = (*best).max(grade);
            }
            match &r.effect {
                Effect::Build { kind } => {
                    let best = if exact { &mut raw } else { &mut fleet }.entry(kind).or_insert(0);
                    *best = (*best).max(grade);
                }
                Effect::Commission { kind } if exact => {
                    let precision = raw[kind.as_str()];
                    let best = fleet.entry(kind).or_insert(0);
                    *best = (*best).max(precision);
                }
                Effect::Repair { kind, .. } if broken.contains(kind.as_str()) => {
                    let revived = s.assets.values().filter(|a| a.site == site && a.kind == *kind);
                    let precision = revived.map(|a| a.precision).max().unwrap_or(0);
                    let best = fleet.entry(kind).or_insert(0);
                    *best = (*best).max(precision);
                }
                _ => {}
            }
        }
        if before == (possible.len(), stock.clone(), fleet.clone(), raw.clone()) {
            return possible;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CycleReport {
    pub cycles: i64,
    /// Cycles at whose end every batch contracted up to the previous cycle had
    /// been delivered. This is bounded survival, never a perpetual claim.
    pub served: i64,
    pub first_failure: Option<i64>,
    /// Observable state of the world when service first failed.
    pub root_cause: Option<Diagnosis>,
    pub served_at_end: bool,
    /// First cycle at which no plan whatsoever could run the service again.
    pub irrecoverable_at: Option<i64>,
    /// Lowest generation among commissioned assets, per kind.
    pub min_generation: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Diagnosis {
    pub tick: i64,
    /// Capabilities with no commissioned asset at all.
    pub lost_capabilities: Vec<String>,
    /// Capabilities present but below the precision some recipe demands.
    pub imprecise_capabilities: Vec<String>,
    pub exhausted_reserves: Vec<String>,
    pub energy: i64,
    pub active_conditions: Vec<String>,
}

pub fn diagnose(world: &World, site: &str, service: &str) -> Diagnosis {
    let (spec, s) = (&*world.spec, &world.state);
    let (mut lost, mut imprecise) = (BTreeSet::new(), BTreeSet::new());
    let mut exhausted = BTreeSet::new();
    for id in &spec.sites[site].authorized {
        let r = &spec.recipes[id];
        if r.exports && id != service {
            continue;
        }
        for u in &r.uses {
            let able = s.assets.values().filter(|a| {
                a.site == site
                    && a.status == AssetStatus::Available
                    && spec.kinds[&a.kind].capabilities.contains(&u.capability)
            });
            match able.map(|a| a.precision).max() {
                None => drop(lost.insert(u.capability.clone())),
                Some(p) if p < u.min_precision => drop(imprecise.insert(u.capability.clone())),
                _ => {}
            }
        }
        for (res, n) in &r.extracts {
            if s.sites[site].reserves.get(res).copied().unwrap_or(0) < *n {
                exhausted.insert(res.clone());
            }
        }
    }
    Diagnosis {
        tick: s.tick,
        lost_capabilities: lost.into_iter().collect(),
        imprecise_capabilities: imprecise.into_iter().collect(),
        exhausted_reserves: exhausted.into_iter().collect(),
        energy: s.sites[site].energy,
        active_conditions: s.sites[site].conditions.iter().map(|c| c.what.clone()).collect(),
    }
}

/// Closed loop for `cycles` service cycles; state is never reset. `watch` sees
/// the world after planning and before time advances.
pub fn run(
    world: &mut World,
    p: &Policy,
    cycles: i64,
    entries: &mut Vec<Entry>,
    watch: &mut dyn FnMut(&World),
) -> CycleReport {
    let first = world.state.tick / p.cycle;
    let mut report = CycleReport {
        cycles,
        served: 0,
        first_failure: None,
        root_cause: None,
        served_at_end: false,
        irrecoverable_at: None,
        min_generation: BTreeMap::new(),
    };
    let output = world.spec.recipes[&p.service].outputs.iter().next();
    let (res, per_batch) = output.map(|(r, n)| (r.clone(), *n)).expect("service delivers something");
    for cycle in first + 1..=first + cycles {
        let end = cycle * p.cycle;
        while world.state.tick < end {
            // Once no plan can ever serve again, planning cannot change a verdict.
            let to = if report.irrecoverable_at.is_some() {
                end
            } else {
                act(world, p, entries);
                watch(world);
                let job = world.state.jobs.values().map(|j| j.end).min().unwrap_or(i64::MAX);
                job.min(world.state.tick + p.poll).min(end)
            };
            entries.push(world.apply(Command::Advance { to }).expect("time advances"));
        }
        let delivered = world.state.sites[&p.site].exported.get(&res).copied().unwrap_or(0);
        report.served_at_end = delivered >= (cycle - 1 - p.since) * p.batches_per_cycle * per_batch;
        if report.served_at_end {
            report.served += 1;
            continue;
        }
        if report.first_failure.is_none() {
            report.first_failure = Some(cycle);
            report.root_cause = Some(diagnose(world, &p.site, &p.service));
        }
        if report.irrecoverable_at.is_none()
            && !possible_with(world, &p.site, p.exact_commissioning).contains(&p.service)
        {
            report.irrecoverable_at = Some(cycle);
        }
    }
    for kind in p.fleet.keys() {
        let live = world.state.assets.values().filter(|a| a.kind == *kind && a.status == AssetStatus::Available);
        if let Some(g) = live.map(|a| a.generation).min() {
            report.min_generation.insert(kind.clone(), g);
        }
    }
    report
}
