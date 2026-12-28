// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Check a bound on the long-run export rate of every schedule.
//!
//! The bound and its certificate are computed elsewhere
//! (`audit/iccr3/reference/rate_ref.py`). This module rebuilds the constraints
//! from the specification by itself and checks, in exact arithmetic, that the
//! multipliers offered are non-negative and dominate the objective in every
//! column. That is the whole proof: by weak duality no rates that satisfy the
//! constraints export faster. Contract: `audit/iccr3/round56/DEFINITIONS.md`.

use crate::kernel::{AssetStatus, Command, Event, World};
use crate::spec::*;
use crate::sustain::{bench, exported, moves, play, Bench, Lasso, Move};
use crate::worlds::Rng;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// A non-negative integer of any size, least significant limb first.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Nat(Vec<u32>);

impl Nat {
    fn of(mut n: u128) -> Nat {
        let mut limbs = vec![];
        while n > 0 {
            limbs.push(n as u32);
            n >>= 32;
        }
        Nat(limbs)
    }

    fn parse(text: &str) -> Option<Nat> {
        let mut n = Nat(vec![]);
        for c in text.chars() {
            n = n.times(&Nat::of(10)).plus(&Nat::of(c.to_digit(10)? as u128));
        }
        (!text.is_empty()).then_some(n)
    }

    fn trim(mut self) -> Nat {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }

    fn plus(&self, other: &Nat) -> Nat {
        let (mut out, mut carry) = (vec![], 0u64);
        for i in 0..self.0.len().max(other.0.len()) {
            let sum = carry + *self.0.get(i).unwrap_or(&0) as u64 + *other.0.get(i).unwrap_or(&0) as u64;
            out.push(sum as u32);
            carry = sum >> 32;
        }
        out.push(carry as u32);
        Nat(out).trim()
    }

    /// `self - other`, which must not be negative.
    fn minus(&self, other: &Nat) -> Nat {
        let (mut out, mut borrow) = (vec![], 0i64);
        for i in 0..self.0.len() {
            let mut d = self.0[i] as i64 - borrow - *other.0.get(i).unwrap_or(&0) as i64;
            borrow = (d < 0) as i64;
            if d < 0 {
                d += 1 << 32;
            }
            out.push(d as u32);
        }
        Nat(out).trim()
    }

    fn times(&self, other: &Nat) -> Nat {
        let mut out = vec![0u32; self.0.len() + other.0.len() + 1];
        for (i, a) in self.0.iter().enumerate() {
            let mut carry = 0u64;
            for (j, b) in other.0.iter().enumerate() {
                let t = out[i + j] as u64 + *a as u64 * *b as u64 + carry;
                out[i + j] = t as u32;
                carry = t >> 32;
            }
            let mut k = i + other.0.len();
            while carry > 0 {
                let t = out[k] as u64 + carry;
                out[k] = t as u32;
                carry = t >> 32;
                k += 1;
            }
        }
        Nat(out).trim()
    }

    fn order(&self, other: &Nat) -> Ordering {
        self.0.len().cmp(&other.0.len()).then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

/// A fraction, not reduced; the denominator is positive.
#[derive(Clone, Debug)]
struct Ratio {
    negative: bool,
    top: Nat,
    bottom: Nat,
}

impl Ratio {
    fn of(top: i64, bottom: i64) -> Ratio {
        Ratio { negative: top < 0, top: Nat::of(top.unsigned_abs() as u128), bottom: Nat::of(bottom as u128) }
    }

    fn parse(text: &str) -> Option<Ratio> {
        let (negative, rest) = text.strip_prefix('-').map_or((false, text), |r| (true, r));
        let (top, bottom) = rest.split_once('/').unwrap_or((rest, "1"));
        let bottom = Nat::parse(bottom)?;
        (!bottom.0.is_empty()).then_some(Ratio { negative, top: Nat::parse(top)?, bottom })
    }

    fn plus(&self, other: &Ratio) -> Ratio {
        let (a, b) = (self.top.times(&other.bottom), other.top.times(&self.bottom));
        let bottom = self.bottom.times(&other.bottom);
        if self.negative == other.negative {
            return Ratio { negative: self.negative, top: a.plus(&b), bottom };
        }
        match a.order(&b) {
            Ordering::Less => Ratio { negative: other.negative, top: b.minus(&a), bottom },
            _ => Ratio { negative: self.negative, top: a.minus(&b), bottom },
        }
    }

    fn times(&self, other: &Ratio) -> Ratio {
        Ratio {
            negative: self.negative != other.negative,
            top: self.top.times(&other.top),
            bottom: self.bottom.times(&other.bottom),
        }
    }

    fn order(&self, other: &Ratio) -> Ordering {
        let (a, b) = (self.top.times(&other.bottom), other.top.times(&self.bottom));
        match (self.negative && !self.top.0.is_empty(), other.negative && !other.top.0.is_empty()) {
            (false, false) => a.order(&b),
            (true, true) => b.order(&a),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
        }
    }
}

type Objective = BTreeMap<String, Ratio>;

/// Coefficients, the bound per tick, and the allowance over all time.
type Row = (BTreeMap<String, Ratio>, Ratio, Ratio);

/// What a kind of machine can give, from the specification alone.
struct Machine {
    present: i64,
    life: i64,
    /// Use beyond the health there is, each time it enters service: the last
    /// use may cost more than is left, and one ageing may fall outside.
    spell: i64,
    /// Repairs it can undergo, and the health they can restore in all.
    repairs: i64,
    mendable: i64,
}

fn machine(spec: &WorldSpec, site: &SiteSpec, kind: &str, slack: bool) -> Machine {
    let k = &spec.kinds[kind];
    let recipes = || site.authorized.iter().map(|r| &spec.recipes[r]);
    let worst = recipes().flat_map(|r| &r.uses).filter(|u| k.capabilities.contains(&u.capability)).map(|u| u.wear);
    let restore = recipes()
        .filter_map(|r| match &r.effect {
            Effect::Repair { kind: mended, restore } if mended == kind => Some(*restore),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let (mut repairs, mut mendable, mut top) = (0, 0, k.life);
    while k.fatigue > 0 && top > k.fatigue {
        top -= k.fatigue;
        repairs += 1;
        mendable += restore.min(top);
    }
    Machine {
        present: site.assets.iter().filter(|a| a.kind == kind).count() as i64,
        life: k.life,
        spell: if slack { worst.max().unwrap_or(0).max(k.ageing).max(1) - 1 + k.ageing } else { 0 },
        repairs,
        mendable,
    }
}

/// Rows `sum(coefficient * variable) <= bound` over non-negative variables,
/// and the objective. One site, no design axes. Without `slack` the rows forget
/// that a worn machine's last use may cost more than is left: they are then
/// false, and `audit` must notice.
fn constraints(spec: &WorldSpec, slack: bool) -> Result<(BTreeMap<String, Row>, Objective), String> {
    if spec.sites.len() != 1 {
        return Err("the bound is for one site".into());
    }
    if spec.kinds.values().any(|k| !k.axes.is_empty()) {
        return Err("a world with design axes has no fixed lives or speeds".into());
    }
    if !spec.hidden.disturbances.is_empty() {
        return Err("the bound is for calm worlds".into());
    }
    let site = spec.sites.values().next().expect("one site");
    let machines: BTreeMap<&String, Machine> = spec.kinds.keys().map(|k| (k, machine(spec, site, k, slack))).collect();
    // What the first machines and stocks allow once.
    let once = |row: &str| -> i64 {
        let (what, of) = row.split_once('/').unwrap_or((row, ""));
        let count = |value: fn(&Machine) -> i64| machines.get(&of.to_string()).map_or(0, |m| m.present * value(m));
        match what {
            "stock" => site.inventory.get(of).copied().unwrap_or(0),
            "reserve" => site.reserves.get(of).map_or(0, |v| v.amount),
            "energy" => site.energy,
            "health" => count(|m| m.life + m.spell),
            "repairs" => count(|m| m.repairs),
            "mendable" => count(|m| m.mendable),
            "scrapped" => count(|_| 1),
            _ => 0,
        }
    };
    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    let mut objective: BTreeMap<String, Ratio> = BTreeMap::new();
    let mut add = |row: String, variable: &str, coefficient: Ratio, bound: i64| {
        let entry =
            rows.entry(row.clone()).or_insert_with(|| (BTreeMap::new(), Ratio::of(bound, 1), Ratio::of(once(&row), 1)));
        let sum = entry.0.get(variable).map_or(coefficient.clone(), |old| old.plus(&coefficient));
        entry.0.insert(variable.to_string(), sum);
    };
    let mut mended = std::collections::BTreeSet::new();
    let whole = |n: i64| Ratio::of(n, 1);
    for name in &site.authorized {
        let r = &spec.recipes[name];
        let (x, good) = (format!("x/{name}"), Ratio::of(r.yield_ppm, PPM));
        for (resource, n) in &r.inputs {
            add(format!("stock/{resource}"), &x, whole(*n), 0);
        }
        for (resource, n) in &r.outputs {
            let made = whole(*n).times(&good);
            if r.exports {
                let sum = objective.get(&x).map_or(made.clone(), |old| old.plus(&made));
                objective.insert(x.clone(), sum);
            } else {
                add(format!("stock/{resource}"), &x, whole(-*n).times(&good), 0);
            }
        }
        for (resource, n) in &r.extracts {
            add(format!("reserve/{resource}"), &x, whole(*n), site.reserves.get(resource).map_or(0, |v| v.regen));
        }
        add("energy".into(), &x, whole(r.energy).plus(&whole(-r.releases).times(&good)), 0);
        for u in &r.uses {
            add(format!("time/{}", u.capability), &x, whole(r.duration), 0);
            let makers: Vec<&String> =
                spec.kinds.iter().filter(|(_, k)| k.capabilities.contains(&u.capability)).map(|(n, _)| n).collect();
            if let [only] = makers[..] {
                add(format!("health/{only}"), &x, whole(u.wear), 0);
            }
        }
        match &r.effect {
            Effect::Commission { kind } => add(format!("built/{kind}"), &x, whole(1), 0),
            Effect::Build { kind } => {
                let m = &machines[kind];
                let mut gives = |row: &str, n: i64| add(format!("{row}/{kind}"), &x, whole(-n).times(&good), 0);
                gives("built", 1);
                gives("scrapped", 1);
                gives("health", m.life + m.spell);
                if spec.kinds[kind].fatigue > 0 {
                    gives("repairs", m.repairs);
                    gives("mendable", m.mendable);
                }
            }
            Effect::Scrap { kind } => add(format!("scrapped/{kind}"), &x, whole(1), 0),
            Effect::Repair { kind, restore } => {
                let k = &spec.kinds[kind];
                add(format!("health/{kind}"), &x, whole(-machines[kind].spell), 0);
                add(format!("mended/{kind}"), &x, whole(-(*restore).min(k.life - k.fatigue)), 0);
                mended.insert(kind.clone());
                if k.fatigue > 0 {
                    add(format!("repairs/{kind}"), &x, whole(1), 0);
                }
            }
            _ => {}
        }
    }
    for kind in &mended {
        let m = format!("m/{kind}");
        add(format!("health/{kind}"), &m, whole(-1), 0);
        add(format!("mended/{kind}"), &m, whole(1), 0);
        if spec.kinds[kind].fatigue > 0 {
            add(format!("mendable/{kind}"), &m, whole(1), 0);
        }
    }
    add("energy".into(), "g", whole(-1), 0);
    add("sun".into(), "g", whole(1), site.energy_inflow);
    add("generators".into(), "g", whole(1), 0);
    let room = site.space.max(machines.iter().map(|(k, m)| m.present * spec.kinds[*k].space).sum());
    for (kind, k) in &spec.kinds {
        let a = format!("a/{kind}");
        add("generators".into(), &a, whole(-k.generates), 0);
        add("space".into(), &a, whole(k.space), room);
        add(format!("health/{kind}"), &a, Ratio::of(k.ageing, spec.epoch), 0);
        for capability in &k.capabilities {
            add(format!("time/{capability}"), &a, whole(-k.slots), 0);
        }
    }
    Ok((rows, objective))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bound {
    pub schema: String,
    /// Pieces per tick as `p/q`; `None` if the constraints do not bound it.
    pub bound: Option<String>,
    /// Pieces beyond `bound * ticks` that the start allows, over all time.
    pub once: Option<String>,
    /// Multiplier per constraint.
    pub dual: BTreeMap<String, String>,
    /// Rates that attain the bound, which shows it cannot be lowered by
    /// these constraints.
    pub rates: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checked {
    pub bound: String,
    pub once: String,
    pub constraints: usize,
    pub variables: usize,
    /// Whether the offered rates satisfy every constraint and attain the bound.
    pub attained: bool,
    pub positive: bool,
}

/// Accept the bound only if the multipliers prove it.
pub fn check(spec: &WorldSpec, offered: &Bound) -> Result<Checked, String> {
    let (rows, objective) = constraints(spec, true)?;
    let claim = offered.bound.as_ref().ok_or("no bound is offered")?;
    let claimed = Ratio::parse(claim).ok_or("the bound is not a fraction")?;
    let extra = offered.once.as_ref().ok_or("no allowance is offered")?;
    let allowed = Ratio::parse(extra).ok_or("the allowance is not a fraction")?;
    let zero = Ratio::of(0, 1);
    let mut dual = BTreeMap::new();
    for (row, y) in &offered.dual {
        let y = Ratio::parse(y).ok_or(format!("multiplier of {row} is not a fraction"))?;
        if !rows.contains_key(row) || y.order(&zero) == Ordering::Less {
            return Err(format!("multiplier of {row} is negative or belongs to no constraint"));
        }
        dual.insert(row.clone(), y);
    }
    let mut variables: BTreeMap<&String, Ratio> = BTreeMap::new();
    let (mut value, mut start) = (zero.clone(), zero.clone());
    for (row, y) in &dual {
        let (terms, bound, once) = &rows[row];
        value = value.plus(&y.times(bound));
        start = start.plus(&y.times(once));
        for (variable, coefficient) in terms {
            let sum = variables.get(variable).map_or(y.times(coefficient), |old| old.plus(&y.times(coefficient)));
            variables.insert(variable, sum);
        }
    }
    let all: std::collections::BTreeSet<&String> =
        rows.values().flat_map(|(terms, _, _)| terms.keys()).chain(objective.keys()).collect();
    for variable in &all {
        let (held, wanted) = (variables.get(*variable).unwrap_or(&zero), objective.get(*variable).unwrap_or(&zero));
        if held.order(wanted) == Ordering::Less {
            return Err(format!("the multipliers do not cover {variable}"));
        }
    }
    if value.order(&claimed) != Ordering::Equal || start.order(&allowed) != Ordering::Equal {
        return Err("the multipliers prove another bound than the one claimed".into());
    }
    // The rates are no part of the proof; they show the bound is the optimum.
    let mut rates = BTreeMap::new();
    for (variable, x) in &offered.rates {
        rates.insert(variable, Ratio::parse(x).ok_or(format!("rate of {variable} is not a fraction"))?);
    }
    let within = rates.values().all(|x| x.order(&zero) != Ordering::Less)
        && rates.keys().all(|v| all.contains(*v))
        && rows.values().all(|(terms, bound, _)| {
            let used = terms
                .iter()
                .fold(zero.clone(), |sum, (v, c)| rates.get(v).map_or(sum.clone(), |x| sum.plus(&c.times(x))));
            used.order(bound) != Ordering::Greater
        });
    let exported =
        objective.iter().fold(zero.clone(), |sum, (v, c)| rates.get(v).map_or(sum.clone(), |x| sum.plus(&c.times(x))));
    Ok(Checked {
        bound: claim.clone(),
        once: extra.clone(),
        constraints: rows.len(),
        variables: all.len(),
        attained: within && exported.order(&claimed) == Ordering::Equal,
        positive: claimed.order(&zero) == Ordering::Greater,
    })
}

/// What an actual run did, held against every constraint after every tick.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Audit {
    pub ticks: i64,
    pub exported: i64,
    /// Constraints evaluated: rows times ticks.
    pub checks: i64,
    /// Rows met with equality at some tick after the first.
    pub tight: std::collections::BTreeSet<String>,
    /// Rows that some tick breaks, with the first such tick.
    pub broken: BTreeMap<String, i64>,
}

struct Auditor {
    rows: BTreeMap<String, Row>,
    /// Completions, machine-ticks in service, energy generated.
    done: BTreeMap<String, i64>,
    seen: Audit,
}

impl Auditor {
    fn new(spec: &WorldSpec, slack: bool) -> Result<Auditor, String> {
        Ok(Auditor { rows: constraints(spec, slack)?.0, done: BTreeMap::new(), seen: Audit::default() })
    }

    /// Let one tick pass and check every row.
    fn tick(&mut self, world: &mut World) -> Result<(), String> {
        for a in world.state.assets.values().filter(|a| a.status == AssetStatus::Available) {
            *self.done.entry(format!("a/{}", a.kind)).or_default() += 1;
        }
        let to = world.state.tick + 1;
        for event in world.apply(Command::Advance { to })?.events {
            if let Event::JobCompleted { recipe, .. } = event {
                *self.done.entry(format!("x/{recipe}")).or_default() += 1;
            }
        }
        let site = world.state.sites.values().next().expect("one site");
        self.done.insert("g".into(), site.energy_ledger.generated);
        self.seen.ticks += 1;
        let ticks = Ratio::of(self.seen.ticks, 1);
        let left = |row: &Row, done: &BTreeMap<String, i64>| {
            let used = row.0.iter().fold(Ratio::of(0, 1), |sum, (v, c)| match done.get(v) {
                Some(n) => sum.plus(&c.times(&Ratio::of(*n, 1))),
                None => sum,
            });
            row.1.times(&ticks).plus(&row.2).plus(&Ratio::of(-1, 1).times(&used))
        };
        // The health mended is whatever the rows about mending still allow.
        let zero = Ratio::of(0, 1);
        let mut mended: BTreeMap<String, Ratio> = BTreeMap::new();
        for (name, row) in &self.rows {
            if let Some(kind) = name.strip_prefix("mended/").or(name.strip_prefix("mendable/")) {
                let allowed = left(row, &self.done);
                let least = mended.get(kind).filter(|old| old.order(&allowed) == Ordering::Less).cloned();
                mended.insert(kind.to_string(), least.unwrap_or(allowed));
            }
        }
        for (name, row) in &self.rows {
            if name.starts_with("mended/") || name.starts_with("mendable/") {
                continue;
            }
            let mut margin = left(row, &self.done);
            if let Some(m) = name.strip_prefix("health/").and_then(|kind| mended.get(kind)) {
                margin = margin.plus(m);
            }
            self.seen.checks += 1;
            match margin.order(&zero) {
                Ordering::Less => {
                    self.seen.broken.entry(name.clone()).or_insert(self.seen.ticks);
                }
                Ordering::Equal => {
                    self.seen.tight.insert(name.clone());
                }
                Ordering::Greater => {}
            }
        }
        self.seen.exported = exported(world);
        Ok(())
    }
}

/// Run a schedule, its cycle over and over, for `ticks` ticks and hold it
/// against the rows.
pub fn audit(spec: &WorldSpec, lasso: &Lasso, ticks: i64) -> Result<Audit, String> {
    let (mut world, mut auditor) = (World::new(spec.clone())?, Auditor::new(spec, true)?);
    for step in lasso.prefix.iter().chain(lasso.cycle.iter().cycle()) {
        if auditor.seen.ticks >= ticks {
            break;
        }
        match step {
            Move::Wait => auditor.tick(&mut world)?,
            start => drop(play(&mut world, start)?),
        }
    }
    Ok(auditor.seen)
}

/// A workbench with everything about wear, ageing, repair and yield drawn at
/// random, so that machines die in every way the kernel knows.
pub fn rough(seed: u64) -> WorldSpec {
    let mut r = Rng(seed);
    let mut pick = |low, high| r.range(low, high);
    let life = pick(2, 14);
    let mut spec = bench(Bench {
        life,
        mass: pick(2, 4),
        regen: pick(0, 3),
        space: pick(2, 5),
        stock: 20,
        reserve: 60,
        ..Bench::default()
    });
    spec.name = format!("rough-{seed}");
    spec.epoch = pick(1, 5);
    let rig = spec.kinds.get_mut("rig").expect("rig");
    (rig.ageing, rig.slots, rig.generates) = (pick(0, 3), pick(1, 2), pick(1, 4));
    rig.fatigue = pick(0, life / 2);
    let mut repair = spec.recipes["commission"].clone();
    repair.effect = Effect::Repair { kind: "rig".into(), restore: pick(1, life) };
    repair.inputs = [("ore".to_string(), 1)].into();
    repair.waste_g = 1000;
    spec.recipes.insert("repair".into(), repair);
    for recipe in spec.recipes.values_mut() {
        recipe.uses[0].wear = pick(0, 4);
        recipe.duration = pick(1, 3);
    }
    spec.recipes.get_mut("build").expect("build").yield_ppm = pick(5, 10) * PPM / 10;
    spec.recipes.get_mut("serve").expect("serve").yield_ppm = pick(5, 10) * PPM / 10;
    let site = spec.sites.get_mut("bench").expect("bench");
    (site.energy, site.energy_store, site.energy_inflow) = (20, 30, pick(2, 6));
    site.assets = vec![site.assets[0].clone(); pick(1, 2) as usize];
    site.authorized.insert("repair".into());
    spec
}

/// Random play in a rough world, held against the rows.
pub fn audit_rough(seed: u64, ticks: i64, slack: bool) -> Result<Audit, String> {
    let spec = rough(seed);
    let (mut world, mut auditor) = (World::new(spec.clone())?, Auditor::new(&spec, slack)?);
    let mut r = Rng(seed ^ 0x5eed);
    for _ in 0..ticks {
        for _ in 0..4 {
            let offered = moves(&world);
            // Some offers are refused, and some ticks nothing is asked.
            let step = r.pick(&offered);
            if *step != Move::Wait {
                let _ = play(&mut world, step);
            }
        }
        auditor.tick(&mut world)?;
    }
    Ok(auditor.seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions_agree_with_machine_integers() {
        let mut r = Rng(7);
        for _ in 0..20_000 {
            let mut draw = || (r.range(-(1 << 40), 1 << 40), r.range(1, 1 << 20));
            let ((a, b), (c, d)) = (draw(), draw());
            let (x, y) = (Ratio::of(a, b), Ratio::of(c, d));
            let (a, b, c, d) = (a as i128, b as i128, c as i128, d as i128);
            assert_eq!(x.order(&y), (a * d).cmp(&(c * b)));
            let is = |z: &Ratio, top: i128, bottom: i128| {
                let text = Ratio::parse(&format!("{top}/{bottom}")).unwrap();
                assert_eq!(z.order(&text), Ordering::Equal);
            };
            is(&x.plus(&y), a * d + c * b, b * d);
            is(&x.times(&y), a * c, b * d);
        }
        assert!(Ratio::parse("1/0").is_none() && Ratio::parse("x").is_none() && Ratio::parse("").is_none());
    }
}
