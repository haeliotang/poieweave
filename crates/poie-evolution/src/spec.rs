// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Versioned world specification. All quantities are integers: mass in grams,
//! energy in kJ, time in ticks, ratios in parts per million (ppm).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA: &str = "poie.iccr3-world/1";
pub const PPM: i64 = 1_000_000;
pub type Amounts = BTreeMap<String, i64>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldSpec {
    pub schema: String,
    pub name: String,
    /// Ticks between ageing passes.
    pub epoch: i64,
    pub resources: BTreeMap<String, ResourceSpec>,
    pub kinds: BTreeMap<String, KindSpec>,
    pub recipes: BTreeMap<String, RecipeSpec>,
    pub sites: BTreeMap<String, SiteSpec>,
    #[serde(default)]
    pub links: Vec<LinkSpec>,
    /// Never shown to a planner: future disturbances and true design gains.
    #[serde(default)]
    pub hidden: Hidden,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hidden {
    #[serde(default)]
    pub disturbances: Vec<Scheduled>,
    /// `kind/axis` -> percent of the nominal gain that is physically realised.
    #[serde(default)]
    pub truth_pct: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceSpec {
    pub unit: String,
    pub mass_g: i64,
    /// Usable energy stored in one piece, for energy carriers.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub energy: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindSpec {
    pub mass_g: i64,
    pub space: i64,
    pub slots: i64,
    pub life: i64,
    /// Permanent loss of maximum health per repair.
    pub fatigue: i64,
    /// Health lost per epoch even when idle.
    pub ageing: i64,
    pub capabilities: BTreeSet<String>,
    #[serde(default)]
    pub generates: i64,
    #[serde(default)]
    pub stores: i64,
    #[serde(default)]
    pub haul_g: i64,
    #[serde(default)]
    pub axes: BTreeMap<String, AxisSpec>,
    /// Infrastructure an available machine of this kind adds to its site.
    #[serde(default, skip_serializing_if = "Amounts::is_empty")]
    pub provides: Amounts,
}

/// One declared dimension of a design space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AxisSpec {
    pub effect: AxisEffect,
    pub max_level: i64,
    /// Nominal gain per level, percent of the base value.
    pub gain_pct: i64,
    pub added_inputs: Amounts,
    pub added_energy: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AxisEffect {
    Life,
    Speed,
    Energy,
    Generation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Use {
    pub capability: String,
    pub min_precision: i64,
    pub wear: i64,
    /// Whether this tool's precision bounds the grade of the product.
    pub sets_grade: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Convert, extract or export material.
    Transform,
    /// Build one uncommissioned asset of this kind.
    Build {
        kind: String,
    },
    Commission {
        kind: String,
    },
    Repair {
        kind: String,
        restore: i64,
    },
    /// Dismantle an asset; its mass becomes outputs plus waste.
    Scrap {
        kind: String,
    },
    /// Pay for a design of this kind; yields knowledge, not performance.
    Research {
        kind: String,
    },
    /// Wear a prototype to measure its design.
    Validate {
        kind: String,
    },
}

impl Effect {
    /// Kind of the pre-existing asset the job operates on.
    pub fn target_kind(&self) -> Option<&str> {
        match self {
            Effect::Commission { kind }
            | Effect::Repair { kind, .. }
            | Effect::Scrap { kind }
            | Effect::Validate { kind } => Some(kind),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeSpec {
    pub effect: Effect,
    #[serde(default)]
    pub inputs: Amounts,
    #[serde(default)]
    pub min_grade: i64,
    /// Taken from site reserves rather than inventory.
    #[serde(default)]
    pub extracts: Amounts,
    #[serde(default)]
    pub outputs: Amounts,
    /// Outputs leave the world as delivered service instead of entering stock.
    #[serde(default)]
    pub exports: bool,
    /// Declared process loss; must close the mass balance exactly.
    pub waste_g: i64,
    pub uses: Vec<Use>,
    pub energy: i64,
    /// Energy handed to the site when the job completes; it must come out of
    /// the carriers consumed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub releases: i64,
    pub duration: i64,
    #[serde(default = "ppm")]
    pub yield_ppm: i64,
    #[serde(default)]
    pub grade_delta: i64,
    #[serde(default = "full_grade")]
    pub max_grade: i64,
    /// Infrastructure held from start to end, such as power lines, crane
    /// hours or places in a hazard zone.
    #[serde(default, skip_serializing_if = "Amounts::is_empty")]
    pub occupies: Amounts,
}

pub(crate) fn is_zero(n: &i64) -> bool {
    *n == 0
}
fn ppm() -> i64 {
    PPM
}
fn full_grade() -> i64 {
    1000
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReserveSpec {
    pub amount: i64,
    pub capacity: i64,
    /// Declared boundary inflow, units per tick (0 = non-renewable).
    pub regen: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedAsset {
    pub kind: String,
    pub precision: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteSpec {
    pub space: i64,
    pub energy: i64,
    pub energy_store: i64,
    /// Declared boundary inflow limit, energy per tick.
    pub energy_inflow: i64,
    pub reserves: BTreeMap<String, ReserveSpec>,
    pub inventory: Amounts,
    pub inventory_grade: i64,
    pub assets: Vec<SeedAsset>,
    pub authorized: BTreeSet<String>,
    /// Infrastructure that is simply there: units per service.
    #[serde(default, skip_serializing_if = "Amounts::is_empty")]
    pub infrastructure: Amounts,
    /// Limits on what may be spent, by meter: `energy`, `consume/<resource>`,
    /// `extract/<resource>` or `start/<recipe>`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub budgets: BTreeMap<String, BudgetSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetSpec {
    pub limit: i64,
    /// The meter returns to zero at every multiple of this; 0 means never.
    pub period: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkSpec {
    pub from: String,
    pub to: String,
    pub delay: i64,
    /// Energy per started kilogram.
    pub energy_per_kg: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scheduled {
    pub tick: i64,
    pub site: String,
    pub what: Disturbance,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Disturbance {
    /// Break up to `count` assets of a kind, lowest id first.
    AssetFailure {
        kind: String,
        count: i64,
    },
    /// Convert up to `count` assets of a kind to waste, lowest id first,
    /// optionally sparing generations above `max_generation`.
    AssetDestruction {
        kind: String,
        count: i64,
        #[serde(default)]
        max_generation: Option<i64>,
    },
    StockLoss {
        resource: String,
        ppm: i64,
    },
    ReserveLoss {
        resource: String,
        ppm: i64,
    },
    EnergyDrought {
        ppm: i64,
        duration: i64,
    },
    YieldDrop {
        ppm: i64,
        duration: i64,
    },
    WearSurge {
        ppm: i64,
        duration: i64,
    },
    RegenDrop {
        ppm: i64,
        duration: i64,
    },
    LinkOutage {
        to: String,
        duration: i64,
    },
}

/// Physical characteristics of a kind after applying a design.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Performance {
    pub life: i64,
    pub speed_pct: i64,
    pub energy_pct: i64,
    pub generates: i64,
}

impl KindSpec {
    /// `truth` maps an axis to the realised percent of its nominal gain.
    pub fn performance(&self, levels: &Amounts, truth: impl Fn(&str) -> i64) -> Performance {
        let mut p = Performance { life: self.life, speed_pct: 100, energy_pct: 100, generates: self.generates };
        for (axis, level) in levels {
            let Some(spec) = self.axes.get(axis) else { continue };
            let gain = (spec.gain_pct * level * truth(axis)).div_euclid(100);
            match spec.effect {
                AxisEffect::Life => p.life = (p.life * (100 + gain) / 100).max(1),
                AxisEffect::Speed => p.speed_pct = (p.speed_pct + gain).max(10),
                AxisEffect::Energy => p.energy_pct = (p.energy_pct - gain).max(10),
                AxisEffect::Generation => p.generates = (p.generates * (100 + gain) / 100).max(0),
            }
        }
        p
    }
}

impl WorldSpec {
    pub fn mass(&self, amounts: &Amounts) -> i64 {
        amounts.iter().map(|(r, n)| self.resources[r].mass_g * n).sum()
    }

    /// Energy stored in carriers.
    pub fn stored(&self, amounts: &Amounts) -> i64 {
        amounts.iter().map(|(r, n)| self.resources[r].energy * n).sum()
    }

    pub fn added_inputs(&self, kind: &str, levels: &Amounts) -> Amounts {
        let mut total = Amounts::new();
        for (axis, level) in levels {
            for (r, n) in &self.kinds[kind].axes[axis].added_inputs {
                *total.entry(r.clone()).or_default() += n * level;
            }
        }
        total
    }

    /// Fail-closed static validation, including exact per-recipe mass balance.
    pub fn validate(&self) -> Result<(), String> {
        let err = |m: String| Err(m);
        if self.schema != SCHEMA {
            return err(format!("schema {} is not {SCHEMA}", self.schema));
        }
        if self.epoch <= 0 {
            return err("epoch must be positive".into());
        }
        let known = |a: &Amounts, at: &str| -> Result<(), String> {
            for (r, n) in a {
                if !self.resources.contains_key(r) {
                    return Err(format!("{at}: unknown resource {r}"));
                }
                if *n < 0 {
                    return Err(format!("{at}: negative amount of {r}"));
                }
            }
            Ok(())
        };
        for (id, r) in &self.resources {
            if r.mass_g < 0 || r.energy < 0 {
                return err(format!("resource {id}: negative mass or energy"));
            }
        }
        for (id, k) in &self.kinds {
            if k.mass_g < 0 || k.space < 0 || k.slots < 1 || k.life < 1 || k.fatigue < 0 || k.ageing < 0 {
                return err(format!("kind {id}: invalid physical parameters"));
            }
            if k.provides.values().any(|n| *n < 0) {
                return err(format!("kind {id}: provides a negative amount"));
            }
            for (axis, a) in &k.axes {
                known(&a.added_inputs, &format!("kind {id} axis {axis}"))?;
                if a.max_level < 1 || a.added_energy < 0 {
                    return err(format!("kind {id} axis {axis}: invalid"));
                }
            }
        }
        for (id, r) in &self.recipes {
            known(&r.inputs, id)?;
            known(&r.extracts, id)?;
            known(&r.outputs, id)?;
            if r.duration < 1 || r.energy < 0 || r.waste_g < 0 || !(0..=PPM).contains(&r.yield_ppm) {
                return err(format!("recipe {id}: invalid parameters"));
            }
            if r.uses.iter().any(|u| u.wear < 0) || r.occupies.values().any(|n| *n < 0) {
                return err(format!("recipe {id}: negative wear or occupation"));
            }
            let kind = match &r.effect {
                Effect::Transform => None,
                Effect::Build { kind } | Effect::Research { kind } => Some(kind.as_str()),
                other => other.target_kind(),
            };
            let kind_mass = match kind {
                Some(k) => self.kinds.get(k).ok_or(format!("recipe {id}: unknown kind {k}"))?.mass_g,
                None => 0,
            };
            let mut into = self.mass(&r.inputs) + self.mass(&r.extracts);
            let mut out = self.mass(&r.outputs) + r.waste_g;
            match r.effect {
                Effect::Build { .. } => out += kind_mass,
                Effect::Scrap { .. } => into += kind_mass,
                _ => {}
            }
            if into != out {
                return err(format!("recipe {id}: mass imbalance, {into} g in and {out} g out"));
            }
            let spent = self.stored(&r.inputs) + self.stored(&r.extracts);
            let gained = self.stored(&r.outputs) + r.releases - spent;
            let misplaced = r.releases != 0 && r.effect != Effect::Transform;
            if r.releases < 0 || misplaced || gained > r.energy {
                return err(format!("recipe {id}: yields {gained} more energy than it holds and draws {}", r.energy));
            }
            // A thriftier tool must not charge a carrier with less than it stores.
            let thrifty = |k: &KindSpec| k.axes.values().any(|a| a.effect == AxisEffect::Energy);
            let able = |u: &Use| self.kinds.values().any(|k| k.capabilities.contains(&u.capability) && thrifty(k));
            if gained > 0 && r.uses.iter().any(able) {
                return err(format!("recipe {id}: charges a carrier with a tool whose energy use can be redesigned"));
            }
        }
        for (id, s) in &self.sites {
            known(&s.inventory, id)?;
            if s.energy < 0 || s.energy > s.energy_store || s.energy_inflow < 0 {
                return err(format!("site {id}: invalid energy"));
            }
            for (r, v) in &s.reserves {
                if !self.resources.contains_key(r) || v.amount < 0 || v.amount > v.capacity || v.regen < 0 {
                    return err(format!("site {id}: invalid reserve {r}"));
                }
            }
            if let Some(a) = s.assets.iter().find(|a| !self.kinds.contains_key(&a.kind)) {
                return err(format!("site {id}: unknown kind {}", a.kind));
            }
            if s.assets.iter().map(|a| self.kinds[&a.kind].space).sum::<i64>() > s.space {
                return err(format!("site {id}: initial assets exceed space"));
            }
            if s.infrastructure.values().any(|n| *n < 0) {
                return err(format!("site {id}: negative infrastructure"));
            }
            for (meter, b) in &s.budgets {
                let measurable = match meter.split_once('/') {
                    None => meter == "energy",
                    Some(("consume" | "extract", r)) => self.resources.contains_key(r),
                    Some(("start", r)) => self.recipes.contains_key(r),
                    Some(_) => false,
                };
                if !measurable || b.limit < 0 || b.period < 0 {
                    return err(format!("site {id}: invalid budget {meter}"));
                }
            }
            if let Some(r) = s.authorized.iter().find(|r| !self.recipes.contains_key(*r)) {
                return err(format!("site {id}: authorizes unknown recipe {r}"));
            }
        }
        for l in &self.links {
            if !self.sites.contains_key(&l.from)
                || !self.sites.contains_key(&l.to)
                || l.delay < 1
                || l.energy_per_kg < 0
            {
                return err(format!("invalid link {} -> {}", l.from, l.to));
            }
        }
        if self.hidden.disturbances.iter().any(|d| d.tick < 1 || !self.sites.contains_key(&d.site)) {
            return err("disturbance at unknown site or before tick 1".into());
        }
        if self.hidden.disturbances.windows(2).any(|w| w[0].tick > w[1].tick) {
            return err("disturbances must be ordered by tick".into());
        }
        Ok(())
    }

    /// The part of the specification a planner may read.
    pub fn public(&self) -> WorldSpec {
        WorldSpec { hidden: Hidden::default(), ..self.clone() }
    }
}
