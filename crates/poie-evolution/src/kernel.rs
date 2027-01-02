// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deterministic event-sourced kernel. A command either applies completely and
//! is journalled, or is rejected and leaves the state byte-identical.

use crate::index::Index;
use crate::spec::{Amounts, BudgetSpec, Disturbance, Effect, Performance, WorldSpec, PPM};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lot {
    pub id: u64,
    pub qty: i64,
    pub grade: i64,
    /// Producing job, 0 for declared initial stock.
    pub origin: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetStatus {
    Uncommissioned,
    Available,
    Failed,
    InTransit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    pub kind: String,
    pub design: Option<String>,
    pub site: String,
    pub status: AssetStatus,
    pub health: i64,
    pub max_health: i64,
    pub precision: i64,
    /// 0 for seed assets, else 1 + the *lowest* generation among its makers.
    pub generation: i64,
    pub makers: Vec<u64>,
    pub made_by: u64,
    pub mass_g: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub site: String,
    pub recipe: String,
    pub design: Option<String>,
    pub start: i64,
    pub end: i64,
    pub tools: Vec<u64>,
    pub target: Option<u64>,
    pub mass_g: i64,
    /// Material built into the asset beyond the base kind.
    pub added_g: i64,
    pub input_grade: i64,
    pub input_lots: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shipment {
    pub from: String,
    pub to: String,
    pub arrives: i64,
    pub vehicle: u64,
    pub lots: BTreeMap<String, Vec<Lot>>,
    pub assets: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesignStatus {
    Researched,
    Validated,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub kind: String,
    pub levels: Amounts,
    pub status: DesignStatus,
    pub parent: Option<String>,
    pub measured: Option<Performance>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    /// `energy`, `yield`, `wear`, `regen` or `link:<site>`.
    pub what: String,
    pub ppm: i64,
    pub until: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EnergyLedger {
    pub initial: i64,
    pub generated: i64,
    pub used: i64,
    /// Recovered from energy carriers.
    #[serde(default, skip_serializing_if = "crate::spec::is_zero")]
    pub released: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub energy: i64,
    pub energy_ledger: EnergyLedger,
    pub reserves: Amounts,
    pub lots: BTreeMap<String, Vec<Lot>>,
    pub waste_g: i64,
    pub exported: Amounts,
    /// Declared renewable inflow actually received.
    pub regenerated: Amounts,
    pub conditions: Vec<Condition>,
    /// Fractional good units (ppm) owed per `recipe/product`, so that long-run
    /// output equals the yield exactly instead of rounding single pieces away.
    pub yield_carry: Amounts,
    /// Budgeted amounts spent in the current period, by meter.
    #[serde(default, skip_serializing_if = "Amounts::is_empty")]
    pub spent: Amounts,
}

/// A job waiting until everything it needs is there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub site: String,
    pub recipe: String,
    pub tools: Vec<u64>,
    pub target: Option<u64>,
    pub design: Option<String>,
    pub placed: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MassLedger {
    pub initial_g: i64,
    pub regenerated_g: i64,
    pub exported_g: i64,
    /// Reserve destroyed by a declared disturbance.
    pub lost_g: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub tick: i64,
    pub next_id: u64,
    pub next_disturbance: usize,
    pub sites: BTreeMap<String, Site>,
    pub assets: BTreeMap<u64, Asset>,
    pub jobs: BTreeMap<u64, Job>,
    pub shipments: BTreeMap<u64, Shipment>,
    pub designs: BTreeMap<String, Design>,
    pub mass: MassLedger,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub orders: BTreeMap<u64, Order>,
    /// Derived; absent from anything stored, compared or hashed.
    #[serde(skip)]
    pub index: Index,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Consignment {
    pub from: String,
    pub to: String,
    pub vehicle: u64,
    #[serde(default)]
    pub resources: Amounts,
    #[serde(default)]
    pub assets: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Start {
        site: String,
        recipe: String,
        /// One asset per recipe use, in declaration order.
        tools: Vec<u64>,
        #[serde(default)]
        target: Option<u64>,
        #[serde(default)]
        design: Option<String>,
    },
    /// Declare design parameters and start paying for their research.
    Research {
        site: String,
        recipe: String,
        tools: Vec<u64>,
        design: String,
        levels: Amounts,
        #[serde(default)]
        parent: Option<String>,
    },
    /// All consignments depart, or none does. Two opposite legs form a trade.
    Ship {
        legs: Vec<Consignment>,
    },
    Advance {
        to: i64,
    },
    /// As `Start`, but wait in line until it can start.
    Order {
        site: String,
        recipe: String,
        tools: Vec<u64>,
        #[serde(default)]
        target: Option<u64>,
        #[serde(default)]
        design: Option<String>,
    },
    Cancel {
        order: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    JobStarted { job: u64, end: i64, energy: i64 },
    JobCompleted { job: u64, recipe: String, tick: i64 },
    JobAborted { job: u64, recipe: String, tick: i64, asset: u64 },
    AssetCreated { asset: u64, job: u64, generation: i64, precision: i64 },
    AssetCommissioned { asset: u64, tick: i64 },
    AssetRepaired { asset: u64, health: i64, max_health: i64 },
    AssetFailed { asset: u64, tick: i64, cause: String },
    AssetRetired { asset: u64, tick: i64, cause: String },
    DesignResearched { design: String },
    DesignValidated { design: String, measured: Performance },
    Shipped { shipment: u64, arrives: i64 },
    Arrived { shipment: u64, tick: i64 },
    Disturbed { tick: i64, index: usize },
    OrderPlaced { order: u64 },
    OrderStarted { order: u64, job: u64 },
    OrderCancelled { order: u64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub seq: u64,
    pub command: Command,
    pub events: Vec<Event>,
    /// SHA-256 over the previous link and this entry's content.
    pub chain: String,
}

#[derive(Clone, Debug)]
pub struct World {
    pub spec: Arc<WorldSpec>,
    pub state: State,
    pub seq: u64,
    pub chain: String,
}

pub fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Canonical JSON: object keys sorted, no whitespace.
pub fn canonical<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value).expect("serializable").to_string()
}

pub fn link(previous: &str, seq: u64, command: &Command, events: &[Event]) -> String {
    sha(canonical(&(previous, seq, command, events)).as_bytes())
}

type Res<T> = Result<T, String>;

fn deny<T>(message: impl Into<String>) -> Res<T> {
    Err(message.into())
}

impl State {
    pub fn digest(&self) -> String {
        sha(canonical(self).as_bytes())
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Number of active jobs holding an asset as tool or target.
    pub fn load(&self, asset: u64) -> i64 {
        if self.index.live() {
            return self.index.held(asset);
        }
        let jobs = self.jobs.values().filter(|j| j.tools.contains(&asset) || j.target == Some(asset)).count();
        let trips = self.shipments.values().filter(|s| s.vehicle == asset).count();
        (jobs + trips) as i64
    }

    pub fn stock(&self, site: &str, resource: &str, min_grade: i64) -> i64 {
        self.sites[site]
            .lots
            .get(resource)
            .map_or(0, |lots| lots.iter().filter(|l| l.grade >= min_grade).map(|l| l.qty).sum())
    }

    /// The assets at a site, by identity.
    pub fn assets_at<'a>(&'a self, site: &'a str) -> Box<dyn Iterator<Item = (u64, &'a Asset)> + 'a> {
        if self.index.live() {
            return Box::new(self.index.assets(site).map(|id| (id, &self.assets[&id])));
        }
        Box::new(self.assets.iter().filter(move |(_, a)| a.site == site).map(|(id, a)| (*id, a)))
    }

    /// The jobs at a site, by identity.
    pub fn jobs_at<'a>(&'a self, site: &'a str) -> Box<dyn Iterator<Item = (u64, &'a Job)> + 'a> {
        if self.index.live() {
            return Box::new(self.index.jobs(site).map(|id| (id, &self.jobs[&id])));
        }
        Box::new(self.jobs.iter().filter(move |(_, j)| j.site == site).map(|(id, j)| (*id, j)))
    }

    pub fn space_used(&self, spec: &WorldSpec, site: &str) -> i64 {
        let built: i64 = self.assets_at(site).map(|(_, a)| spec.kinds[&a.kind].space).sum();
        let building: i64 = self
            .jobs_at(site)
            .filter_map(|(_, j)| match &spec.recipes.get(&j.recipe)?.effect {
                Effect::Build { kind } => Some(spec.kinds[kind].space),
                _ => None,
            })
            .sum();
        let room = |s: &Shipment| s.assets.iter().map(|a| spec.kinds[&self.assets[a].kind].space).sum::<i64>();
        let arriving: i64 = if self.index.live() {
            self.index.inbound(site).map(|id| room(&self.shipments[&id])).sum()
        } else {
            self.shipments.values().filter(|s| s.to == site).map(room).sum()
        };
        built + building + arriving
    }

    /// Units of a service that exist at a site now.
    pub fn capacity(&self, spec: &WorldSpec, site: &str, service: &str) -> i64 {
        let own = spec.sites[site].infrastructure.get(service).copied().unwrap_or(0);
        let live = self.assets_at(site).filter(|(_, a)| a.status == AssetStatus::Available);
        own + live.filter_map(|(_, a)| spec.kinds[&a.kind].provides.get(service)).sum::<i64>()
    }

    /// Units of a service held by running jobs.
    pub fn occupied(&self, spec: &WorldSpec, site: &str, service: &str) -> i64 {
        self.jobs_at(site).filter_map(|(_, j)| spec.recipes.get(&j.recipe)?.occupies.get(service)).sum()
    }

    /// First service, by name, of which more is held than exists.
    pub fn overloaded(&self, spec: &WorldSpec, site: &str) -> Option<String> {
        let held = self.jobs_at(site).filter_map(|(_, j)| spec.recipes.get(&j.recipe));
        let services: BTreeSet<&String> = held.flat_map(|r| r.occupies.keys()).collect();
        services.into_iter().find(|x| self.occupied(spec, site, x) > self.capacity(spec, site, x)).cloned()
    }

    // Everything that comes, goes or changes hands passes through here.

    fn add_asset(&mut self, id: u64, a: Asset) {
        self.index.asset_in(id, &a);
        self.assets.insert(id, a);
    }

    fn add_job(&mut self, id: u64, j: Job) {
        self.index.job_in(id, &j);
        self.jobs.insert(id, j);
    }

    fn end_job(&mut self, id: u64) -> Option<Job> {
        let j = self.jobs.remove(&id)?;
        self.index.job_out(id, &j);
        Some(j)
    }

    fn add_trip(&mut self, id: u64, x: Shipment) {
        self.index.trip_in(id, &x);
        self.shipments.insert(id, x);
    }

    fn end_trip(&mut self, id: u64) -> Option<Shipment> {
        let x = self.shipments.remove(&id)?;
        self.index.trip_out(id, &x);
        Some(x)
    }

    fn set_status(&mut self, id: u64, status: AssetStatus) {
        let a = self.assets.get_mut(&id).expect("known asset");
        a.status = status;
        self.index.changed(&a.site);
    }
}

/// Book amounts against the budgets that meter them, or nothing at all.
fn spend(site: &mut Site, budgets: &BTreeMap<String, BudgetSpec>, amounts: &[(String, i64)]) -> Res<()> {
    let mut spent = site.spent.clone();
    for (meter, n) in amounts.iter().filter(|(_, n)| *n > 0) {
        if let Some(b) = budgets.get(meter) {
            let total = spent.entry(meter.clone()).or_default();
            *total += n;
            if *total > b.limit {
                return deny(format!("the budget for {meter} is spent"));
            }
        }
    }
    site.spent = spent;
    Ok(())
}

impl World {
    pub fn new(spec: WorldSpec) -> Res<World> {
        spec.validate()?;
        let mut state = State {
            tick: 0,
            next_id: 0,
            next_disturbance: 0,
            sites: BTreeMap::new(),
            assets: BTreeMap::new(),
            jobs: BTreeMap::new(),
            shipments: BTreeMap::new(),
            designs: BTreeMap::new(),
            mass: MassLedger::default(),
            orders: BTreeMap::new(),
            index: Index::default(),
        };
        for (name, s) in &spec.sites {
            let mut lots = BTreeMap::new();
            for (r, qty) in s.inventory.iter().filter(|(_, q)| **q > 0) {
                let id = state.id();
                lots.insert(r.clone(), vec![Lot { id, qty: *qty, grade: s.inventory_grade, origin: 0 }]);
            }
            for a in &s.assets {
                let k = &spec.kinds[&a.kind];
                let id = state.id();
                let asset = Asset {
                    kind: a.kind.clone(),
                    design: None,
                    site: name.clone(),
                    status: AssetStatus::Available,
                    health: k.life,
                    max_health: k.life,
                    precision: a.precision,
                    generation: 0,
                    makers: vec![],
                    made_by: 0,
                    mass_g: k.mass_g,
                };
                state.assets.insert(id, asset);
            }
            let site = Site {
                energy: s.energy,
                energy_ledger: EnergyLedger { initial: s.energy, ..Default::default() },
                reserves: s.reserves.iter().map(|(r, v)| (r.clone(), v.amount)).collect(),
                lots,
                waste_g: 0,
                exported: Amounts::new(),
                regenerated: Amounts::new(),
                conditions: vec![],
                yield_carry: Amounts::new(),
                spent: Amounts::new(),
            };
            state.sites.insert(name.clone(), site);
        }
        state.index = Index::of(&state, &spec);
        let chain = sha(canonical(&spec).as_bytes());
        let mut world = World { spec: Arc::new(spec), state, seq: 0, chain };
        world.state.mass.initial_g = world.present_mass();
        Ok(world)
    }

    /// Matter currently inside the world boundary.
    pub fn present_mass(&self) -> i64 {
        let lots = |m: &BTreeMap<String, Vec<Lot>>| -> i64 {
            m.iter().map(|(r, ls)| self.spec.resources[r].mass_g * ls.iter().map(|l| l.qty).sum::<i64>()).sum()
        };
        let s = &self.state;
        s.sites.values().map(|x| lots(&x.lots) + x.waste_g + self.spec.mass(&x.reserves)).sum::<i64>()
            + s.assets.values().map(|a| a.mass_g).sum::<i64>()
            + s.jobs.values().map(|j| j.mass_g).sum::<i64>()
            + s.shipments.values().map(|x| lots(&x.lots)).sum::<i64>()
    }

    pub fn performance(&self, kind: &str, design: Option<&str>) -> Performance {
        let none = Amounts::new();
        let levels = design.and_then(|d| self.state.designs.get(d)).map_or(&none, |d| &d.levels);
        self.spec.kinds[kind]
            .performance(levels, |axis| *self.spec.hidden.truth_pct.get(&format!("{kind}/{axis}")).unwrap_or(&100))
    }

    /// Apply one command. On rejection nothing changes.
    pub fn apply(&mut self, command: Command) -> Res<Entry> {
        let events = match &command {
            Command::Start { site, recipe, tools, target, design } => {
                if matches!(self.spec.recipes.get(recipe).map(|r| &r.effect), Some(Effect::Research { .. })) {
                    return deny("research must declare design levels");
                }
                self.start(site, recipe, tools, *target, design.as_deref())?
            }
            Command::Research { site, recipe, tools, design, levels, parent } => {
                self.research(site, recipe, tools, design, levels, parent)?
            }
            Command::Ship { legs } => self.ship(legs)?,
            Command::Advance { to } => {
                if *to <= self.state.tick {
                    return deny("time must advance");
                }
                self.advance(*to)
            }
            Command::Order { site, recipe, tools, target, design } => {
                self.order(site, recipe, tools, *target, design)?
            }
            Command::Cancel { order } => {
                self.state.orders.remove(order).ok_or("no such order")?;
                vec![Event::OrderCancelled { order: *order }]
            }
        };
        self.seq += 1;
        self.chain = link(&self.chain, self.seq, &command, &events);
        Ok(Entry { seq: self.seq, command, events, chain: self.chain.clone() })
    }

    /// What can never change is checked now, everything else when its turn comes.
    fn order(
        &mut self,
        site: &str,
        recipe: &str,
        tools: &[u64],
        target: Option<u64>,
        design: &Option<String>,
    ) -> Res<Vec<Event>> {
        let r = self.spec.recipes.get(recipe).ok_or("unknown recipe")?;
        if !self.spec.sites.get(site).ok_or("unknown site")?.authorized.contains(recipe) {
            return deny(format!("{recipe} is not authorized at {site}"));
        }
        if matches!(r.effect, Effect::Research { .. })
            || tools.len() != r.uses.len()
            || target.is_some() != r.effect.target_kind().is_some()
        {
            return deny("such an order could never start");
        }
        let id = self.state.id();
        let placed = self.state.tick;
        let order = Order {
            site: site.into(),
            recipe: recipe.into(),
            tools: tools.to_vec(),
            target,
            design: design.clone(),
            placed,
        };
        self.state.orders.insert(id, order);
        let mut events = vec![Event::OrderPlaced { order: id }];
        self.serve_orders(&mut events);
        Ok(events)
    }

    /// First come, first served per machine: an order may overtake an earlier
    /// one only if they share no asset.
    fn serve_orders(&mut self, events: &mut Vec<Event>) {
        let mut awaited = BTreeSet::new();
        for (id, o) in self.state.orders.clone() {
            let assets: Vec<u64> = o.tools.iter().chain(&o.target).copied().collect();
            if !assets.iter().any(|a| awaited.contains(a)) {
                if let Ok(started) = self.start(&o.site, &o.recipe, &o.tools, o.target, o.design.as_deref()) {
                    self.state.orders.remove(&id);
                    events.push(Event::OrderStarted { order: id, job: self.state.next_id });
                    events.extend(started);
                    continue;
                }
            }
            awaited.extend(assets);
        }
    }

    fn research(
        &mut self,
        site: &str,
        recipe: &str,
        tools: &[u64],
        design: &str,
        levels: &Amounts,
        parent: &Option<String>,
    ) -> Res<Vec<Event>> {
        let Some(Effect::Research { kind }) = self.spec.recipes.get(recipe).map(|r| r.effect.clone()) else {
            return deny("not a research recipe");
        };
        if self.state.designs.contains_key(design)
            || self.state.jobs.values().any(|j| j.design.as_deref() == Some(design))
        {
            return deny("design already exists");
        }
        if levels.is_empty() || self.state.designs.values().any(|d| d.kind == kind && d.levels == *levels) {
            return deny("design is not new");
        }
        for (axis, level) in levels {
            match self.spec.kinds[&kind].axes.get(axis) {
                Some(a) if (1..=a.max_level).contains(level) => {}
                _ => return deny(format!("level {level} of {axis} is outside the authorized design space")),
            }
        }
        if let Some(p) = parent {
            if self.state.designs.get(p).is_none_or(|d| d.kind != kind) {
                return deny("unknown parent design");
            }
        }
        let events = self.start(site, recipe, tools, None, Some(design))?;
        let record = Design {
            kind,
            levels: levels.clone(),
            status: DesignStatus::Researched,
            parent: parent.clone(),
            measured: None,
        };
        self.state.designs.insert(design.into(), record);
        Ok(events)
    }

    /// A design is knowledge only once its research job has completed.
    fn known_design(&self, design: &str) -> Option<&Design> {
        let pending = self.state.jobs.values().any(|j| {
            j.design.as_deref() == Some(design)
                && matches!(self.spec.recipes[&j.recipe].effect, Effect::Research { .. })
        });
        if pending {
            None
        } else {
            self.state.designs.get(design)
        }
    }

    fn start(
        &mut self,
        site: &str,
        recipe: &str,
        tools: &[u64],
        target: Option<u64>,
        design: Option<&str>,
    ) -> Res<Vec<Event>> {
        let spec = self.spec.clone();
        let r = spec.recipes.get(recipe).ok_or("unknown recipe")?;
        let s = spec.sites.get(site).ok_or("unknown site")?;
        if !s.authorized.contains(recipe) {
            return deny(format!("{recipe} is not authorized at {site}"));
        }
        if tools.len() != r.uses.len() {
            return deny("one tool per use is required");
        }
        if tools.iter().chain(target.iter()).collect::<BTreeSet<_>>().len() != tools.len() + target.iter().count() {
            return deny("an asset cannot be counted twice in one job");
        }
        let (mut speed, mut energy_pct) = (i64::MAX, 0);
        for (id, u) in tools.iter().zip(&r.uses) {
            let a = self.state.assets.get(id).ok_or("unknown tool")?;
            let k = &spec.kinds[&a.kind];
            if a.site != site || a.status != AssetStatus::Available {
                return deny(format!("tool {id} is not available at {site}"));
            }
            if !k.capabilities.contains(&u.capability) {
                return deny(format!("tool {id} lacks capability {}", u.capability));
            }
            if a.precision < u.min_precision {
                return deny(format!("tool {id} precision {} is below {}", a.precision, u.min_precision));
            }
            if self.state.index.is_target(*id) {
                return deny(format!("tool {id} is itself being worked on"));
            }
            if self.state.load(*id) >= k.slots {
                return deny(format!("tool {id} has no free capacity"));
            }
            let p = self.performance(&a.kind, a.design.as_deref());
            speed = speed.min(p.speed_pct);
            energy_pct = energy_pct.max(p.energy_pct);
        }
        if tools.is_empty() {
            (speed, energy_pct) = (100, 100);
        }
        match (r.effect.target_kind(), target) {
            (None, None) => {}
            (Some(kind), Some(id)) => {
                let a = self.state.assets.get(&id).ok_or("unknown target")?;
                if a.kind != kind || a.site != site || self.state.load(id) > 0 {
                    return deny("target has the wrong kind, place or is busy");
                }
                let validated = |d: &Option<String>| match d {
                    None => true,
                    Some(d) => self.state.designs[d].status == DesignStatus::Validated,
                };
                let allowed = match r.effect {
                    Effect::Commission { .. } => a.status == AssetStatus::Uncommissioned && validated(&a.design),
                    Effect::Repair { .. } => {
                        matches!(a.status, AssetStatus::Available | AssetStatus::Failed)
                            && a.max_health > spec.kinds[kind].fatigue
                    }
                    Effect::Validate { .. } => {
                        a.status == AssetStatus::Uncommissioned && a.design.is_some() && !validated(&a.design)
                    }
                    _ => a.status != AssetStatus::InTransit,
                };
                if !allowed {
                    return deny(format!("target {id} is not eligible for {recipe}"));
                }
            }
            _ => return deny("target asset does not match the recipe effect"),
        }
        let mut inputs = r.inputs.clone();
        let (mut added_g, mut energy) = (0, r.energy);
        match (&r.effect, design) {
            (_, None) | (Effect::Research { .. }, Some(_)) => {}
            (Effect::Build { kind }, Some(d)) => {
                let known = self.known_design(d).ok_or("design is unknown or still being researched")?;
                if known.kind != *kind {
                    return deny("design belongs to another kind");
                }
                let added = spec.added_inputs(kind, &known.levels);
                added_g = spec.mass(&added);
                for (res, n) in &added {
                    *inputs.entry(res.clone()).or_default() += n;
                }
                energy += known.levels.iter().map(|(a, l)| spec.kinds[kind].axes[a].added_energy * l).sum::<i64>();
            }
            _ => return deny("recipe does not take a design"),
        }
        if let Effect::Build { kind } = &r.effect {
            if self.state.space_used(&spec, site) + spec.kinds[kind].space > s.space {
                return deny("no space for a new asset");
            }
        }
        energy = energy * energy_pct / 100;
        if self.state.sites[site].energy < energy {
            return deny("insufficient energy");
        }
        for (res, n) in &inputs {
            if self.state.stock(site, res, r.min_grade) < *n {
                return deny(format!("insufficient {res}"));
            }
        }
        for (res, n) in &r.extracts {
            if self.state.sites[site].reserves.get(res).copied().unwrap_or(0) < *n {
                return deny(format!("reserve of {res} is exhausted"));
            }
        }
        for (service, n) in &r.occupies {
            if self.state.occupied(&spec, site, service) + n > self.state.capacity(&spec, site, service) {
                return deny(format!("no free {service}"));
            }
        }
        let mut meters = vec![("energy".to_string(), energy), (format!("start/{recipe}"), 1)];
        meters.extend(inputs.iter().map(|(x, n)| (format!("consume/{x}"), *n)));
        meters.extend(r.extracts.iter().map(|(x, n)| (format!("extract/{x}"), *n)));
        let place = self.state.sites.get_mut(site).expect("validated site");
        spend(place, &s.budgets, &meters)?;

        // Every precondition holds: commit.
        place.energy -= energy;
        place.energy_ledger.used += energy;
        let (mut input_grade, mut input_lots) = (i64::MAX, vec![]);
        for (res, n) in &inputs {
            for lot in take(place.lots.entry(res.clone()).or_default(), *n, r.min_grade) {
                input_grade = input_grade.min(lot.grade);
                input_lots.push(lot.id);
            }
        }
        place.lots.retain(|_, l| !l.is_empty());
        for (res, n) in &r.extracts {
            *place.reserves.get_mut(res).expect("validated reserve") -= n;
        }
        let id = self.state.id();
        let start = self.state.tick;
        let end = start + (r.duration * 100 + speed - 1) / speed;
        let job = Job {
            site: site.into(),
            recipe: recipe.into(),
            design: design.map(Into::into),
            start,
            end,
            tools: tools.to_vec(),
            target,
            mass_g: spec.mass(&inputs) + spec.mass(&r.extracts),
            added_g,
            input_grade: if input_grade == i64::MAX { 1000 } else { input_grade },
            input_lots,
        };
        self.state.add_job(id, job);
        Ok(vec![Event::JobStarted { job: id, end, energy }])
    }

    fn ship(&mut self, legs: &[Consignment]) -> Res<Vec<Event>> {
        if legs.is_empty() {
            return deny("no consignment");
        }
        // Legs may interact, so they run on the state itself, and what they
        // touch is put back if one is refused.
        let s = &self.state;
        let sites: Vec<(String, Site)> =
            legs.iter().filter_map(|l| Some((l.from.clone(), s.sites.get(&l.from)?.clone()))).collect();
        let cargo = legs.iter().flat_map(|l| &l.assets);
        let assets: Vec<(u64, Asset)> = cargo.filter_map(|id| Some((*id, s.assets.get(id)?.clone()))).collect();
        let (last, mut sent) = (s.next_id, vec![]);
        let done = self.ship_legs(legs, &mut sent);
        if done.is_err() {
            let s = &mut self.state;
            for id in sent {
                s.end_trip(id);
            }
            for (id, a) in assets {
                s.add_asset(id, a);
            }
            s.sites.extend(sites);
            s.next_id = last;
        }
        done
    }

    fn ship_legs(&mut self, legs: &[Consignment], sent: &mut Vec<u64>) -> Res<Vec<Event>> {
        let staged = &mut self.state;
        let mut events = vec![];
        for leg in legs {
            let spec = &self.spec;
            let l = staged.index.road(&leg.from, &leg.to).map(|i| &spec.links[i]).ok_or("no such link")?;
            let blocked = format!("link:{}", leg.to);
            if staged.sites[&leg.from].conditions.iter().any(|c| c.what == blocked) {
                return deny("link is interrupted");
            }
            let v = staged.assets.get(&leg.vehicle).ok_or("unknown vehicle")?;
            if v.site != leg.from || v.status != AssetStatus::Available || staged.load(leg.vehicle) > 0 {
                return deny("vehicle is not available");
            }
            let haul = spec.kinds[&v.kind].haul_g;
            if leg.assets.iter().collect::<BTreeSet<_>>().len() != leg.assets.len() || leg.assets.contains(&leg.vehicle)
            {
                return deny("an asset cannot be shipped twice");
            }
            let mut cargo_g = 0;
            for (r, n) in &leg.resources {
                if *n < 1 || staged.sites[&leg.from].lots.get(r).map_or(0, |x| x.iter().map(|l| l.qty).sum()) < *n {
                    return deny(format!("insufficient {r} to ship"));
                }
                cargo_g += spec.resources[r].mass_g * n;
            }
            let mut space = 0;
            for id in &leg.assets {
                let a = staged.assets.get(id).ok_or("unknown asset")?;
                if a.site != leg.from || a.status != AssetStatus::Available || staged.load(*id) > 0 {
                    return deny("asset cannot be shipped now");
                }
                cargo_g += a.mass_g;
                space += spec.kinds[&a.kind].space;
            }
            if cargo_g == 0 || cargo_g > haul {
                return deny("cargo is empty or exceeds the vehicle");
            }
            if staged.space_used(spec, &leg.to) + space > spec.sites[&leg.to].space {
                return deny("destination has no space");
            }
            let energy = (cargo_g + 999) / 1000 * l.energy_per_kg;
            let origin = staged.sites.get_mut(&leg.from).expect("linked site");
            if origin.energy < energy {
                return deny("insufficient energy to ship");
            }
            spend(origin, &spec.sites[&leg.from].budgets, &[("energy".into(), energy)])?;
            origin.energy -= energy;
            origin.energy_ledger.used += energy;
            let mut lots = BTreeMap::new();
            for (r, n) in &leg.resources {
                lots.insert(r.clone(), take(origin.lots.get_mut(r).expect("stocked"), *n, i64::MIN));
            }
            origin.lots.retain(|_, l| !l.is_empty());
            for id in &leg.assets {
                let a = staged.assets.get_mut(id).expect("validated asset");
                a.status = AssetStatus::InTransit;
                let site = std::mem::take(&mut a.site);
                staged.index.asset_out(*id, &site);
            }
            if let Some(service) = staged.overloaded(spec, &leg.from) {
                return deny(format!("running jobs still need the {service} to be shipped"));
            }
            let id = staged.id();
            for part in lots.values_mut().flatten() {
                // A split lot gets a fresh identity; its provenance is kept.
                part.id = staged.id();
            }
            let arrives = staged.tick + l.delay;
            let shipment = Shipment {
                from: leg.from.clone(),
                to: leg.to.clone(),
                arrives,
                vehicle: leg.vehicle,
                lots,
                assets: leg.assets.clone(),
            };
            staged.add_trip(id, shipment);
            sent.push(id);
            events.push(Event::Shipped { shipment: id, arrives });
        }
        Ok(events)
    }

    fn next_event(&self, to: i64) -> i64 {
        let s = &self.state;
        let epoch = (s.tick / self.spec.epoch + 1) * self.spec.epoch;
        let scheduled = self.spec.hidden.disturbances.get(s.next_disturbance).map(|d| d.tick);
        let renewals = s.index.periods().map(|p| (s.tick / p + 1) * p);
        // Waiting orders are looked at every tick, however time is advanced.
        let waiting = (!s.orders.is_empty()).then_some(s.tick + 1);
        let lapses = s.index.with_conditions().flat_map(|x| s.sites[x].conditions.iter().map(|c| c.until));
        (s.index.first_end().into_iter())
            .chain(s.index.first_arrival())
            .chain(lapses)
            .chain(scheduled)
            .chain(renewals)
            .chain(waiting)
            .chain([epoch, to])
            .min()
            .expect("non-empty")
    }

    /// Order at each instant: accrual, expiry, new budget periods, disturbance,
    /// arrival, job, ageing, waiting orders.
    fn advance(&mut self, to: i64) -> Vec<Event> {
        let mut events = vec![];
        while self.state.tick < to {
            let t = self.next_event(to);
            self.accrue(t - self.state.tick);
            self.state.tick = t;
            let State { sites, index, .. } = &mut self.state;
            index.conditioned().retain(|name| {
                let site = sites.get_mut(name).expect("declared site");
                site.conditions.retain(|c| c.until > t);
                !site.conditions.is_empty()
            });
            for name in &self.state.index.metered() {
                let limits = &self.spec.sites[name];
                let renewed = |meter: &String| {
                    let period = limits.budgets[meter].period;
                    period > 0 && t % period == 0
                };
                self.state.sites.get_mut(name).expect("declared site").spent.retain(|meter, _| !renewed(meter));
            }
            while self.spec.hidden.disturbances.get(self.state.next_disturbance).is_some_and(|d| d.tick == t) {
                self.disturb(&mut events);
            }
            for id in self.state.index.arriving(t) {
                self.arrive(id, &mut events);
            }
            for id in self.state.index.ending(t) {
                // An earlier completion at this instant may have aborted it.
                if self.state.jobs.contains_key(&id) {
                    self.complete(id, &mut events);
                }
            }
            if t % self.spec.epoch == 0 {
                let ids: Vec<u64> = self.state.assets.keys().copied().collect();
                for id in ids {
                    let ageing = self.spec.kinds[&self.state.assets[&id].kind].ageing;
                    self.wear(id, ageing, "ageing", &mut events);
                }
            }
            self.serve_orders(&mut events);
        }
        events
    }

    fn accrue(&mut self, dt: i64) {
        let spec = self.spec.clone();
        for place in 0..spec.sites.len() {
            if self.state.index.supply(place).is_none() {
                let here = self.state.index.assets_by_place(place).iter().map(|id| &self.state.assets[id]);
                let (mut rate, mut room) = (0, 0);
                for a in here.filter(|a| a.status == AssetStatus::Available) {
                    rate += self.performance(&a.kind, a.design.as_deref()).generates;
                    room += spec.kinds[&a.kind].stores;
                }
                *self.state.index.supply(place) = Some((rate, room));
            }
        }
        // A world has exactly the sites of its specification, in one order.
        let State { sites, index, mass, .. } = &mut self.state;
        for (place, (limits, site)) in spec.sites.values().zip(sites.values_mut()).enumerate() {
            let (mut rate, room) = index.supply(place).expect("just computed");
            let cap = limits.energy_store + room;
            let drop = |what: &str| site.conditions.iter().filter(|c| c.what == what).map(|c| c.ppm).max().unwrap_or(0);
            let (dark, dry) = (drop("energy"), drop("regen"));
            rate = rate.min(limits.energy_inflow) * (PPM - dark) / PPM;
            let gained = (rate * dt).min((cap - site.energy).max(0));
            site.energy += gained;
            site.energy_ledger.generated += gained;
            for (r, v) in &limits.reserves {
                let have = site.reserves.get_mut(r).expect("declared reserve");
                let gained = (v.regen * (PPM - dry) / PPM * dt).min(v.capacity - *have).max(0);
                *have += gained;
                if gained > 0 {
                    *site.regenerated.entry(r.clone()).or_default() += gained;
                    mass.regenerated_g += gained * spec.resources[r].mass_g;
                }
            }
        }
    }

    fn arrive(&mut self, id: u64, events: &mut Vec<Event>) {
        let x = self.state.end_trip(id).expect("due shipment");
        let site = self.state.sites.get_mut(&x.to).expect("linked site");
        for (r, lots) in x.lots {
            site.lots.entry(r).or_default().extend(lots);
        }
        events.push(Event::Arrived { shipment: id, tick: self.state.tick });
        for id in x.assets {
            let a = self.state.assets.get_mut(&id).expect("shipped asset");
            a.status = AssetStatus::Available;
            a.site = x.to.clone();
            let dead = a.health == 0;
            self.state.index.asset_in(id, &self.state.assets[&id]);
            if dead {
                self.fail(id, "ageing", events);
            }
        }
        self.wear(x.vehicle, 1, "haulage", events);
    }

    /// Lower health; at zero the asset fails and any job depending on it aborts.
    fn wear(&mut self, id: u64, amount: i64, cause: &str, events: &mut Vec<Event>) {
        let Some(a) = self.state.assets.get_mut(&id) else { return };
        if a.status == AssetStatus::Failed || amount == 0 {
            return;
        }
        a.health = (a.health - amount).max(0);
        // An asset worn out in transit fails on arrival.
        if a.health == 0 && a.status != AssetStatus::InTransit {
            self.fail(id, cause, events);
        }
    }

    fn fail(&mut self, id: u64, cause: &str, events: &mut Vec<Event>) {
        let tick = self.state.tick;
        let a = self.state.assets.get_mut(&id).expect("failing asset");
        a.status = AssetStatus::Failed;
        a.health = 0;
        let site = a.site.clone();
        self.state.index.changed(&site);
        events.push(Event::AssetFailed { asset: id, tick, cause: cause.into() });
        let hit: Vec<u64> = self.state.jobs_at(&site).filter(|(_, j)| j.tools.contains(&id)).map(|(i, _)| i).collect();
        for job in hit {
            self.abort(job, id, events);
        }
        self.shed(&site, id, events);
    }

    /// When infrastructure is lost, the newest jobs relying on it are aborted
    /// until the rest fits.
    fn shed(&mut self, site: &str, lost: u64, events: &mut Vec<Event>) {
        while let Some(service) = self.state.overloaded(&self.spec, site) {
            let holds = |j: &Job| j.site == site && self.spec.recipes[&j.recipe].occupies.get(&service) > Some(&0);
            let newest = self.state.jobs_at(site).filter(|(_, j)| holds(j)).last().map(|(i, _)| i);
            self.abort(newest.expect("an overload has a holder"), lost, events);
        }
    }

    fn abort(&mut self, id: u64, asset: u64, events: &mut Vec<Event>) {
        let j = self.state.end_job(id).expect("aborting job");
        self.state.sites.get_mut(&j.site).expect("job site").waste_g += j.mass_g;
        if matches!(self.spec.recipes[&j.recipe].effect, Effect::Research { .. }) {
            self.state.designs.remove(j.design.as_ref().expect("research has a design"));
        }
        events.push(Event::JobAborted { job: id, recipe: j.recipe, tick: self.state.tick, asset });
    }

    fn retire(&mut self, id: u64, cause: &str, events: &mut Vec<Event>) -> i64 {
        let a = self.state.assets.remove(&id).expect("retiring asset");
        self.state.index.asset_out(id, &a.site);
        events.push(Event::AssetRetired { asset: id, tick: self.state.tick, cause: cause.into() });
        self.shed(&a.site, id, events);
        a.mass_g
    }

    fn complete(&mut self, id: u64, events: &mut Vec<Event>) {
        let tick = self.state.tick;
        let j = self.state.end_job(id).expect("due job");
        let spec = self.spec.clone();
        let r = &spec.recipes[&j.recipe];
        events.push(Event::JobCompleted { job: id, recipe: j.recipe.clone(), tick });
        let condition = |s: &State, what: &str| {
            s.sites[&j.site].conditions.iter().filter(|c| c.what == what).map(|c| c.ppm).max().unwrap_or(0)
        };
        let quality = r.yield_ppm * (PPM - condition(&self.state, "yield")) / PPM;
        let surge = condition(&self.state, "wear");
        let tool_grade =
            j.tools.iter().zip(&r.uses).filter(|(_, u)| u.sets_grade).map(|(t, _)| self.state.assets[t].precision);
        let grade =
            (tool_grade.min().unwrap_or(j.input_grade).min(j.input_grade) + r.grade_delta).clamp(0, r.max_grade);
        let mut left_g = j.mass_g;
        let carry = &mut self.state.sites.get_mut(&j.site).expect("job site").yield_carry;
        let mut good_units = |product: &str, n: i64| -> i64 {
            let owed = carry.entry(format!("{}/{product}", j.recipe)).or_default();
            let total = *owed + n * quality;
            *owed = total % PPM;
            total / PPM
        };
        let built = matches!(r.effect, Effect::Build { .. }) && good_units("", 1) == 1;
        let good: Vec<(String, i64)> = r.outputs.iter().map(|(res, n)| (res.clone(), good_units(res, *n))).collect();
        carry.retain(|_, owed| *owed != 0);

        match &r.effect {
            Effect::Build { kind } if built => {
                let asset = self.state.id();
                let generation = 1 + j.tools.iter().map(|t| self.state.assets[t].generation).min().unwrap_or(0);
                let mass_g = spec.kinds[kind].mass_g + j.added_g;
                let life = self.performance(kind, j.design.as_deref()).life;
                let made = Asset {
                    kind: kind.clone(),
                    design: j.design.clone(),
                    site: j.site.clone(),
                    status: AssetStatus::Uncommissioned,
                    health: life,
                    max_health: life,
                    precision: grade,
                    generation,
                    makers: j.tools.clone(),
                    made_by: id,
                    mass_g,
                };
                left_g -= mass_g;
                self.state.add_asset(asset, made);
                events.push(Event::AssetCreated { asset, job: id, generation, precision: grade });
            }
            Effect::Commission { .. } => {
                let asset = j.target.expect("commission target");
                let a = &self.state.assets[&asset];
                // It may have aged out while being inspected.
                if a.status == AssetStatus::Uncommissioned {
                    self.state.set_status(asset, AssetStatus::Available);
                    events.push(Event::AssetCommissioned { asset, tick });
                }
            }
            Effect::Repair { kind, restore } => {
                let asset = j.target.expect("repair target");
                let a = self.state.assets.get_mut(&asset).expect("target");
                a.max_health -= spec.kinds[kind].fatigue;
                a.health = (a.health + restore).min(a.max_health);
                let repaired = Event::AssetRepaired { asset, health: a.health, max_health: a.max_health };
                self.state.set_status(asset, AssetStatus::Available);
                events.push(repaired);
            }
            Effect::Scrap { .. } => left_g += self.retire(j.target.expect("scrap target"), "scrapped", events),
            Effect::Research { .. } => {
                events.push(Event::DesignResearched { design: j.design.clone().expect("research design") })
            }
            Effect::Validate { .. } => {
                let asset = &self.state.assets[&j.target.expect("prototype")];
                let design = asset.design.clone().expect("prototype design");
                let measured = self.performance(&asset.kind, Some(&design));
                let record = self.state.designs.get_mut(&design).expect("recorded design");
                record.status = DesignStatus::Validated;
                record.measured = Some(measured.clone());
                events.push(Event::DesignValidated { design, measured });
            }
            Effect::Build { .. } | Effect::Transform => {}
        }

        for (res, good) in good.into_iter().filter(|(_, n)| *n > 0) {
            left_g -= good * spec.resources[&res].mass_g;
            if r.exports {
                self.state.mass.exported_g += good * spec.resources[&res].mass_g;
                let site = self.state.sites.get_mut(&j.site).expect("job site");
                *site.exported.entry(res.clone()).or_default() += good;
            } else {
                let lot = Lot { id: self.state.id(), qty: good, grade, origin: id };
                self.state.sites.get_mut(&j.site).expect("job site").lots.entry(res.clone()).or_default().push(lot);
            }
        }
        let live = self.state.assets_at(&j.site).filter(|(_, a)| a.status == AssetStatus::Available);
        let stores: i64 = live.map(|(_, a)| spec.kinds[&a.kind].stores).sum();
        let place = self.state.sites.get_mut(&j.site).expect("job site");
        place.waste_g += left_g;
        let room = (spec.sites[&j.site].energy_store + stores - place.energy).max(0);
        let released = (r.releases * quality / PPM).min(room);
        place.energy += released;
        place.energy_ledger.released += released;

        for (tool, u) in j.tools.iter().zip(&r.uses) {
            self.wear(*tool, (u.wear * (PPM + surge) + PPM - 1) / PPM, "use", events);
        }
    }

    fn disturb(&mut self, events: &mut Vec<Event>) {
        let index = self.state.next_disturbance;
        self.state.next_disturbance += 1;
        let tick = self.state.tick;
        let d = self.spec.hidden.disturbances[index].clone();
        events.push(Event::Disturbed { tick, index });
        let pick = |s: &State, kind: &str, count: i64, failed: bool, oldest: Option<i64>| -> Vec<u64> {
            s.assets_at(&d.site)
                .filter(|(_, a)| a.kind == *kind && (failed || a.status != AssetStatus::Failed))
                .filter(|(_, a)| oldest.is_none_or(|g| a.generation <= g))
                .map(|(i, _)| i)
                .take(count.max(0) as usize)
                .collect()
        };
        let mut condition = |what: String, ppm: i64, duration: i64| {
            let State { sites, index, .. } = &mut self.state;
            let site = sites.get_mut(&d.site).expect("declared site");
            index.conditioned().insert(d.site.clone());
            site.conditions.push(Condition { what, ppm: ppm.max(0), until: tick + duration.max(1) });
        };
        match &d.what {
            Disturbance::AssetFailure { kind, count } => {
                for id in pick(&self.state, kind, *count, false, None) {
                    self.fail(id, "disturbance", events);
                }
            }
            Disturbance::AssetDestruction { kind, count, max_generation } => {
                for id in pick(&self.state, kind, *count, true, *max_generation) {
                    let uses = |j: &Job| j.tools.contains(&id) || j.target == Some(id);
                    let held: Vec<u64> = self.state.jobs_at(&d.site).filter(|(_, j)| uses(j)).map(|(i, _)| i).collect();
                    for job in held {
                        self.abort(job, id, events);
                    }
                    // A vehicle already on the road is beyond this site's reach.
                    if self.state.load(id) == 0 {
                        let mass = self.retire(id, "destroyed", events);
                        self.state.sites.get_mut(&d.site).expect("declared site").waste_g += mass;
                    }
                }
            }
            Disturbance::StockLoss { resource, ppm } => {
                let site = self.state.sites.get_mut(&d.site).expect("declared site");
                if let Some(lots) = site.lots.get_mut(resource) {
                    let gone = lots.iter().map(|l| l.qty).sum::<i64>() * ppm.clamp(&0, &PPM) / PPM;
                    take(lots, gone, i64::MIN);
                    site.waste_g += gone * self.spec.resources[resource].mass_g;
                }
                site.lots.retain(|_, l| !l.is_empty());
            }
            Disturbance::ReserveLoss { resource, ppm } => {
                let site = self.state.sites.get_mut(&d.site).expect("declared site");
                if let Some(have) = site.reserves.get_mut(resource) {
                    let gone = *have * ppm.clamp(&0, &PPM) / PPM;
                    *have -= gone;
                    self.state.mass.lost_g += gone * self.spec.resources[resource].mass_g;
                }
            }
            Disturbance::EnergyDrought { ppm, duration } => condition("energy".into(), *ppm.min(&PPM), *duration),
            Disturbance::YieldDrop { ppm, duration } => condition("yield".into(), *ppm.min(&PPM), *duration),
            Disturbance::WearSurge { ppm, duration } => condition("wear".into(), *ppm, *duration),
            Disturbance::RegenDrop { ppm, duration } => condition("regen".into(), *ppm.min(&PPM), *duration),
            Disturbance::LinkOutage { to, duration } => condition(format!("link:{to}"), PPM, *duration),
        }
    }
}

/// Remove `qty` units of sufficient grade, first in first out.
fn take(lots: &mut Vec<Lot>, mut qty: i64, min_grade: i64) -> Vec<Lot> {
    let mut taken = vec![];
    for lot in lots.iter_mut().filter(|l| l.grade >= min_grade) {
        if qty == 0 {
            break;
        }
        let n = lot.qty.min(qty);
        lot.qty -= n;
        qty -= n;
        taken.push(Lot { qty: n, ..lot.clone() });
    }
    lots.retain(|l| l.qty > 0);
    taken
}
