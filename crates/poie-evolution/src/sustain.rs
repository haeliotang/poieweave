// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Can a world serve for ever? A question about every schedule, never
//! answered here by running one for a long time.
//!
//! *Sustained* means: some infinite sequence of commands exports infinitely
//! many units. Three things are built on one observation, the [`shape`] of a
//! state: what remains after dropping everything the kernel writes but never
//! reads (the clock beyond its phase, identities beyond their order, the
//! books, waste, lineage).
//!
//! * A [`Lasso`] is a schedule that returns to the shape it started from, or,
//!   in a [`plain`] world, to the same shape with no less stock. Either can be
//!   repeated for ever, so it proves sustained operation.
//! * In a plain world stock only ever helps. Counting every stock of `k` or
//!   more as "any amount" leaves finitely many shapes; if no cycle among them
//!   exports anything, no schedule exports for ever. That is a refutation.
//! * Otherwise the answer is `UNDECIDED`, and says so.
//!
//! Contract and proofs: `audit/iccr3/round54/DEFINITIONS.md`.

use crate::kernel::{sha, AssetStatus, Command, Lot, World};
use crate::spec::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};

/// Stands for "any amount" of a stock.
pub const OMEGA: i64 = 1 << 40;

type Res<T> = Result<T, String>;
type Numbers = BTreeMap<String, i64>;

/// One step of a schedule. Assets are named by their place in the order of
/// their ids, which is all of an identity that the kernel acts on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Move {
    /// Let one tick pass.
    Wait,
    Start {
        site: String,
        recipe: String,
        tools: Vec<usize>,
        #[serde(default)]
        target: Option<usize>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lasso {
    /// `exact`: the cycle returns to the same shape. `dominating`: to the same
    /// shape with at least as much of every stock that is only a number.
    /// `drifting`: the fractions of good pieces carried over may differ too,
    /// if every stock gains one piece for each that fell.
    pub kind: String,
    pub prefix: Vec<Move>,
    pub cycle: Vec<Move>,
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

fn lots_shape(lots: &BTreeMap<String, Vec<Lot>>) -> Value {
    let mut out = serde_json::Map::new();
    for (resource, list) in lots {
        // Neighbours of one grade are one heap: lots are drawn first in first out.
        let mut heaps: Vec<(i64, i64)> = vec![];
        for lot in list {
            match heaps.last_mut() {
                Some(last) if last.1 == lot.grade => last.0 += lot.qty,
                _ => heaps.push((lot.qty, lot.grade)),
            }
        }
        let heaps = heaps.iter().map(|(q, g)| if *q >= OMEGA / 2 { json!(["w", g]) } else { json!([q, g]) });
        out.insert(resource.clone(), heaps.collect());
    }
    Value::Object(out)
}

/// Everything about a state that can influence what happens next.
pub fn shape(world: &World) -> Value {
    let (s, spec) = (&world.state, &world.spec);
    let periods = spec.sites.values().flat_map(|x| x.budgets.values()).map(|b| b.period).filter(|p| *p > 0);
    let period = periods.fold(spec.epoch, |a, b| a / gcd(a, b) * b);
    let rank: BTreeMap<u64, usize> = s.assets.keys().enumerate().map(|(i, id)| (*id, i)).collect();
    let ranks = |ids: &[u64]| -> Vec<Option<usize>> { ids.iter().map(|id| rank.get(id).copied()).collect() };
    let sites: BTreeMap<&String, Value> = s
        .sites
        .iter()
        .map(|(name, x)| {
            let conditions: Vec<Value> =
                x.conditions.iter().map(|c| json!([c.what, c.ppm, c.until - s.tick])).collect();
            let site = json!({
                "energy": x.energy, "reserves": x.reserves, "lots": lots_shape(&x.lots),
                "yield_carry": x.yield_carry, "spent": x.spent, "conditions": conditions,
            });
            (name, site)
        })
        .collect();
    let assets: Vec<Value> = s
        .assets
        .values()
        .map(|a| {
            json!({
                "kind": a.kind, "design": a.design, "site": a.site, "status": a.status, "health": a.health,
                "max_health": a.max_health, "precision": a.precision, "mass_g": a.mass_g,
            })
        })
        .collect();
    let jobs: Vec<Value> = s
        .jobs
        .values()
        .map(|j| {
            json!({
                "site": j.site, "recipe": j.recipe, "design": j.design, "left": j.end - s.tick,
                "tools": ranks(&j.tools), "target": j.target.and_then(|t| rank.get(&t).copied()),
                "mass_g": j.mass_g, "added_g": j.added_g, "input_grade": j.input_grade,
            })
        })
        .collect();
    let shipments: Vec<Value> = s
        .shipments
        .values()
        .map(|x| {
            json!({
                "from": x.from, "to": x.to, "left": x.arrives - s.tick, "vehicle": rank.get(&x.vehicle),
                "lots": lots_shape(&x.lots), "assets": ranks(&x.assets),
            })
        })
        .collect();
    let orders: Vec<Value> = s
        .orders
        .values()
        .map(|o| {
            json!({
                "site": o.site, "recipe": o.recipe, "design": o.design, "tools": ranks(&o.tools),
                "target": o.target.and_then(|t| rank.get(&t).copied()),
            })
        })
        .collect();
    json!({
        "phase": s.tick % period, "pending": spec.hidden.disturbances.len() - s.next_disturbance,
        "sites": sites, "assets": assets, "jobs": jobs, "shipments": shipments, "orders": orders,
        "designs": s.designs,
    })
}

/// Which stocks are only numbers, in any world.
///
/// `None`: every recipe that consumes the resource is blind to its grade (it
/// accepts any grade and its product has the top grade whatever went in), so
/// the lots may be of any grade. `Some(c)`: every recipe that yields it yields
/// grade `c`, so the stock is a number as long as all of it has grade `c`.
/// Resources not listed keep their lots in the shape.
pub fn free_stocks(spec: &WorldSpec) -> BTreeMap<String, Option<i64>> {
    let designed: Vec<&String> =
        spec.kinds.values().flat_map(|k| k.axes.values()).flat_map(|a| a.added_inputs.keys()).collect();
    let blind = |r: &RecipeSpec| r.min_grade <= 0 && r.grade_delta >= r.max_grade;
    // Least fixed point: the grade each recipe is known always to yield.
    let mut grade: BTreeMap<&String, i64> = BTreeMap::new();
    let mut fixed: BTreeMap<&String, i64> = BTreeMap::new();
    loop {
        let before = (grade.len(), fixed.len());
        for (name, r) in &spec.recipes {
            let known = if r.grade_delta >= r.max_grade {
                Some(r.max_grade)
            } else if r.uses.iter().any(|u| u.sets_grade) {
                None
            } else {
                let inputs: Option<Vec<i64>> =
                    r.inputs.iter().filter(|(_, n)| **n > 0).map(|(i, _)| fixed.get(i).copied()).collect();
                inputs.map(|g| (g.into_iter().min().unwrap_or(1000) + r.grade_delta).clamp(0, r.max_grade))
            };
            if let Some(g) = known {
                grade.insert(name, g);
            }
        }
        for resource in spec.resources.keys() {
            let makers: Vec<&String> = spec
                .recipes
                .iter()
                .filter(|(_, r)| !r.exports && r.outputs.get(resource).is_some_and(|n| *n > 0))
                .map(|(n, _)| n)
                .collect();
            let grades: Option<Vec<i64>> = makers.iter().map(|m| grade.get(m).copied()).collect();
            if let Some(grades) = grades {
                if !grades.is_empty() && grades.iter().all(|g| *g == grades[0]) {
                    fixed.insert(resource, grades[0]);
                }
            }
        }
        if (grade.len(), fixed.len()) == before {
            break;
        }
    }
    let mut out = BTreeMap::new();
    for resource in spec.resources.keys().filter(|r| !designed.contains(r)) {
        let users: Vec<&RecipeSpec> =
            spec.recipes.values().filter(|r| r.inputs.get(resource).is_some_and(|n| *n > 0)).collect();
        if users.iter().all(|r| blind(r)) {
            out.insert(resource.clone(), None);
        } else if let Some(c) = fixed.get(resource) {
            out.insert(resource.clone(), Some(*c));
        }
    }
    out
}

/// The free stocks of a shape as numbers, and the shape without them. Fails
/// if a stock that must be of one grade is not.
pub fn split_free(shape: &Value, free: &BTreeMap<String, Option<i64>>) -> Res<(Value, BTreeMap<String, i64>)> {
    let (mut rest, mut stocks) = (shape.clone(), BTreeMap::new());
    for (name, site) in rest["sites"].as_object_mut().expect("sites") {
        let lots = site["lots"].as_object_mut().expect("lots");
        for (resource, wanted) in free {
            let Some(heaps) = lots.remove(resource) else { continue };
            let heaps = heaps.as_array().expect("heaps");
            if wanted.is_some_and(|c| heaps.iter().any(|h| h[1] != json!(c))) {
                return Err(format!("{resource} at {name} is not all of grade {}", wanted.expect("checked")));
            }
            stocks.insert(format!("{name}/{resource}"), heaps.iter().map(|h| h[0].as_i64().unwrap_or(OMEGA)).sum());
        }
    }
    Ok((rest, stocks))
}

/// Take the fractions carried over to the next batch out of a shape, where the
/// product is a free stock or leaves the site.
pub fn split_carry(rest: &mut Value, spec: &WorldSpec, free: &BTreeMap<String, Option<i64>>) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for (name, site) in rest["sites"].as_object_mut().expect("sites") {
        let carry = site["yield_carry"].as_object_mut().expect("yield_carry");
        carry.retain(|key, owed| {
            let (recipe, product) = key.rsplit_once('/').expect("recipe/product");
            let drifts = spec.recipes[recipe].exports || free.contains_key(product);
            if drifts {
                out.insert(format!("{name}/{key}"), owed.as_i64().expect("parts per million"));
            }
            !drifts
        });
    }
    out
}

/// How many carried fractions of a free stock are smaller in `now` than in
/// `was`, per stock (`site/resource`).
pub fn fell(spec: &WorldSpec, was: &BTreeMap<String, i64>, now: &BTreeMap<String, i64>) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for (key, owed) in was {
        let (site, rest) = key.split_once('/').expect("site/recipe/product");
        let (recipe, product) = rest.rsplit_once('/').expect("recipe/product");
        if now.get(key).copied().unwrap_or(0) < *owed && !spec.recipes[recipe].exports {
            *out.entry(format!("{site}/{product}")).or_default() += 1;
        }
    }
    out
}

/// The stocks of a shape, and the shape without them: all of them in a plain
/// world, the free ones elsewhere.
fn split(shape: &Value, spec: &WorldSpec) -> Res<(Value, BTreeMap<String, i64>)> {
    if plain(spec).is_ok() {
        let all = spec.resources.keys().map(|r| (r.clone(), None)).collect();
        return split_free(shape, &all);
    }
    split_free(shape, &free_stocks(spec))
}

/// Why a world is not plain, if it is not. In a plain world every lot and
/// every machine has grade 1000 for ever, so a stock is a number, and the
/// rest of a shape takes finitely many values.
pub fn plain(spec: &WorldSpec) -> Res<()> {
    let no = |why: String| Err(why);
    if spec.sites.len() != 1 || !spec.links.is_empty() {
        return no("more than one site".into());
    }
    if !spec.hidden.disturbances.is_empty() {
        return no("disturbances are scheduled".into());
    }
    for (name, k) in &spec.kinds {
        if !k.axes.is_empty() || k.space < 1 || !k.provides.is_empty() {
            return no(format!("kind {name} can be redesigned, takes no room or provides infrastructure"));
        }
    }
    for (name, r) in &spec.recipes {
        let studies = matches!(r.effect, Effect::Research { .. } | Effect::Validate { .. });
        if studies || r.uses.is_empty() || r.grade_delta != 0 || r.max_grade < 1000 || !r.occupies.is_empty() {
            return no(format!("recipe {name} studies a design, needs no tool, shifts grades or holds infrastructure"));
        }
    }
    let site = spec.sites.values().next().expect("one site");
    if !site.budgets.is_empty() || !site.infrastructure.is_empty() {
        return no("the site has budgets or infrastructure".into());
    }
    if site.inventory_grade != 1000 || site.assets.iter().any(|a| a.precision != 1000) {
        return no("initial stock or machines are not of grade 1000".into());
    }
    Ok(())
}

pub(crate) fn exported(world: &World) -> i64 {
    world.state.sites.values().flat_map(|s| s.exported.values()).sum()
}

/// Apply one move; returns the units exported by it.
pub fn play(world: &mut World, step: &Move) -> Res<i64> {
    let before = exported(world);
    let ids: Vec<u64> = world.state.assets.keys().copied().collect();
    let id = |rank: &usize| ids.get(*rank).copied().ok_or(format!("no asset has rank {rank}"));
    let command = match step {
        Move::Wait => Command::Advance { to: world.state.tick + 1 },
        Move::Start { site, recipe, tools, target } => Command::Start {
            site: site.clone(),
            recipe: recipe.clone(),
            tools: tools.iter().map(id).collect::<Res<_>>()?,
            target: target.as_ref().map(id).transpose()?,
            design: None,
        },
    };
    world.apply(command)?;
    Ok(exported(world) - before)
}

/// Every job that could be asked for now, and waiting. Research, validation,
/// orders and shipments are not moves: see the contract for what that costs.
pub(crate) fn moves(world: &World) -> Vec<Move> {
    let (s, spec) = (&world.state, &world.spec);
    let ids: Vec<(usize, &crate::kernel::Asset)> = s.assets.values().enumerate().collect();
    let mut out = vec![Move::Wait];
    for (site, limits) in &spec.sites {
        for name in &limits.authorized {
            let r = &spec.recipes[name];
            if matches!(r.effect, Effect::Research { .. } | Effect::Validate { .. }) {
                continue;
            }
            let able = |u: &Use| -> Vec<usize> {
                let fit = |a: &crate::kernel::Asset| {
                    a.site == *site
                        && a.status == AssetStatus::Available
                        && a.precision >= u.min_precision
                        && spec.kinds[&a.kind].capabilities.contains(&u.capability)
                };
                ids.iter().filter(|(_, a)| fit(a)).map(|(i, _)| *i).collect()
            };
            let mut crews: Vec<Vec<usize>> = vec![vec![]];
            for u in &r.uses {
                let choice = able(u);
                crews = crews
                    .iter()
                    .flat_map(|c| choice.iter().filter(|i| !c.contains(i)).map(|i| [c.as_slice(), &[*i]].concat()))
                    .collect();
            }
            let targets: Vec<Option<usize>> = match r.effect.target_kind() {
                None => vec![None],
                Some(kind) => {
                    ids.iter().filter(|(_, a)| a.kind == kind && a.site == *site).map(|(i, _)| Some(*i)).collect()
                }
            };
            for tools in &crews {
                for target in &targets {
                    out.push(Move::Start {
                        site: site.clone(),
                        recipe: name.clone(),
                        tools: tools.clone(),
                        target: *target,
                    });
                }
            }
        }
    }
    out
}

/// Replace every stock of `k` or more by "any amount". Returns whether any
/// is, and whether any that some recipe consumes is.
fn saturate(world: &mut World, k: i64) -> (bool, bool) {
    let spec = world.spec.clone();
    let (mut any, mut used) = (false, false);
    for site in world.state.sites.values_mut() {
        for (resource, lots) in site.lots.iter_mut() {
            if lots.iter().map(|l| l.qty).sum::<i64>() >= k {
                lots.truncate(1);
                lots[0].qty = OMEGA;
                any = true;
                used |= spec.recipes.values().any(|r| r.inputs.get(resource).is_some_and(|n| *n > 0));
            }
        }
    }
    (any, used)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proof {
    pub kind: String,
    pub units_per_lap: i64,
    pub laps_replayed: i64,
    pub lap_ticks: i64,
    /// Stock gained per lap; empty for an exact lasso.
    pub growth: BTreeMap<String, i64>,
    /// Carried fractions that fell in the first lap, per stock.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fell: BTreeMap<String, i64>,
}

/// Replay a lasso on a fresh world and check that it closes. This is the
/// whole proof obligation of a certificate; `laps` further laps are replayed
/// only to test the lemma that makes one lap enough.
pub fn check_lasso(spec: &WorldSpec, lasso: &Lasso, laps: i64) -> Res<Proof> {
    replay(spec, lasso, laps, true)
}

/// As [`check_lasso`]; with `strict` off a dominating lasso is replayed even
/// where it proves nothing, to show what goes wrong there.
pub fn replay(spec: &WorldSpec, lasso: &Lasso, laps: i64, strict: bool) -> Res<Proof> {
    let (dominating, drifting) = match lasso.kind.as_str() {
        "exact" => (false, false),
        "dominating" => (true, false),
        "drifting" => (true, true),
        other => return Err(format!("unknown kind of lasso: {other}")),
    };
    let mut world = World::new(spec.clone())?;
    for step in &lasso.prefix {
        play(&mut world, step).map_err(|e| format!("prefix refused: {e}"))?;
    }
    let (start, tick) = (shape(&world), world.state.tick);
    if start["pending"] != json!(0) {
        return Err("disturbances are still to come".into());
    }
    // What must come back exactly, and which stocks may come back larger.
    // An exact lasso keeps every lot in what must come back.
    let apart = |form: &Value| -> Res<(Value, BTreeMap<String, i64>)> {
        if !dominating {
            Ok((form.clone(), BTreeMap::new()))
        } else if strict {
            split(form, spec).map_err(|why| format!("a dominating lasso proves nothing here: {why}"))
        } else {
            split_free(form, &spec.resources.keys().map(|r| (r.clone(), None)).collect())
        }
    };
    let free = if drifting { free_stocks(spec) } else { BTreeMap::new() };
    let apart = |form: &Value| -> Res<(Value, Numbers, Numbers)> {
        let (mut rest, stocks) = if drifting && strict { split_free(form, &free)? } else { apart(form)? };
        let carry = if drifting { split_carry(&mut rest, spec, &free) } else { BTreeMap::new() };
        Ok((rest, stocks, carry))
    };
    // Pieces and fractions together, which a lap must change by the same
    // amount every time: per stock, and for what is exported.
    let potential = |world: &World, stocks: &BTreeMap<String, i64>, carry: &BTreeMap<String, i64>| {
        let mut sum: BTreeMap<String, i64> = stocks.iter().map(|(k, n)| (k.clone(), n * PPM)).collect();
        sum.insert("exported".into(), exported(world) * PPM);
        for (key, owed) in carry {
            let (site, rest) = key.split_once('/').expect("site/recipe/product");
            let (recipe, product) = rest.rsplit_once('/').expect("recipe/product");
            let at = if spec.recipes[recipe].exports { "exported".into() } else { format!("{site}/{product}") };
            *sum.entry(at).or_default() += owed;
        }
        sum
    };
    let (control, base, owed) = apart(&start)?;
    let origin = potential(&world, &base, &owed);
    let lap = |world: &mut World, n: i64| -> Res<(i64, Numbers, Numbers)> {
        let mut units = 0;
        for step in &lasso.cycle {
            units += play(world, step).map_err(|e| format!("lap {n} refused: {e}"))?;
        }
        let (rest, stocks, carry) = apart(&shape(world))?;
        if rest != control {
            return Err(format!("lap {n} does not return to its shape"));
        }
        let mut gain = BTreeMap::new();
        for key in base.keys().chain(stocks.keys()) {
            let (was, is) = (base.get(key).copied().unwrap_or(0), stocks.get(key).copied().unwrap_or(0));
            if is - was != 0 {
                gain.insert(key.clone(), is - was);
            }
        }
        Ok((units, gain, carry))
    };
    let (units, growth, carry) = lap(&mut world, 1)?;
    let lap_ticks = world.state.tick - tick;
    if units < 1 {
        return Err("the cycle exports nothing".into());
    }
    if growth.values().any(|g| *g < 0) || (!dominating && !growth.is_empty()) {
        return Err(format!("the cycle does not close: stocks change by {growth:?}"));
    }
    let fell = fell(spec, &owed, &carry);
    if strict && fell.iter().any(|(stock, n)| growth.get(stock).copied().unwrap_or(0) < *n) {
        return Err(format!("the cycle does not close: {fell:?} carried fractions fell, stocks change by {growth:?}"));
    }
    let now = |stocks: &BTreeMap<String, i64>| -> BTreeMap<String, i64> {
        base.keys()
            .chain(stocks.keys())
            .map(|k| (k.clone(), base.get(k).unwrap_or(&0) + stocks.get(k).unwrap_or(&0)))
            .collect()
    };
    let first = potential(&world, &now(&growth), &carry);
    for n in 2..=laps {
        let (again, total, carry) = lap(&mut world, n)?;
        if drifting {
            let there = potential(&world, &now(&total), &carry);
            let keys: std::collections::BTreeSet<&String> =
                origin.keys().chain(first.keys()).chain(there.keys()).collect();
            let at = |sums: &BTreeMap<String, i64>, key: &String| sums.get(key).copied().unwrap_or(0);
            let steady = keys.iter().all(|k| at(&there, k) - at(&origin, k) == n * (at(&first, k) - at(&origin, k)));
            if !steady || (strict && total.values().any(|g| *g < 0)) {
                return Err(format!("lap {n} breaks the drift lemma"));
            }
            continue;
        }
        let expected: BTreeMap<String, i64> = growth.iter().map(|(r, g)| (r.clone(), g * n)).collect();
        if again != units || total != expected {
            return Err(format!("lap {n} differs from lap 1; the invariance lemma is refuted"));
        }
    }
    Ok(Proof { kind: lasso.kind.clone(), units_per_lap: units, laps_replayed: laps.max(1), lap_ticks, growth, fell })
}

/// How long a schedule keeps going when its cycle is simply repeated: laps
/// completed, units exported and ticks passed before the first refusal, or
/// `None` for the refusal if `most` laps all ran. This is a finite run and
/// proves nothing about the future.
pub fn endure(spec: &WorldSpec, lasso: &Lasso, most: i64) -> Res<(i64, i64, i64, Option<String>)> {
    let mut world = World::new(spec.clone())?;
    let mut units = 0;
    for step in &lasso.prefix {
        units += play(&mut world, step).map_err(|e| format!("prefix refused: {e}"))?;
    }
    for lap in 0..most {
        for step in &lasso.cycle {
            match play(&mut world, step) {
                Ok(n) => units += n,
                Err(why) => return Ok((lap, units, world.state.tick, Some(why))),
            }
        }
    }
    Ok((most, units, world.state.tick, None))
}

/// Test, not prove, the two lemmas the certificates rest on.
///
/// *Invariance*: two states of one shape have successors of the same shapes,
/// exporting the same. Every time the search arrives at a known shape by
/// another route it holds a second state of that shape, and compares.
///
/// *Monotonicity* (plain worlds): with more stock every move is still
/// accepted and leads to the same shape with that much more stock.
///
/// Returns (pairs compared, moves replayed with more stock, violations).
pub fn lemmas(spec: &WorldSpec, k: i64, limit: usize) -> Res<(usize, usize, Vec<String>)> {
    let is_plain = plain(spec).is_ok();
    let after = |world: &World| -> Vec<(Move, String, i64)> {
        let mut out = vec![];
        for step in moves(world) {
            let mut next = world.clone();
            if let Ok(units) = play(&mut next, &step) {
                saturate(&mut next, k);
                out.push((step, shape(&next).to_string(), units));
            }
        }
        out
    };
    let first = World::new(spec.clone())?;
    let mut known: HashMap<String, Vec<(Move, String, i64)>> = HashMap::new();
    let mut frontier = VecDeque::from([first]);
    let (mut pairs, mut richer, mut bad) = (0, 0, vec![]);
    while let Some(world) = frontier.pop_front() {
        let name = shape(&world).to_string();
        let next = after(&world);
        if let Some(seen) = known.get(&name) {
            pairs += 1;
            if *seen != next && bad.len() < 5 {
                bad.push(format!("invariance fails at tick {}: {name}", world.state.tick));
            }
            continue;
        }
        if is_plain && !name.contains("\"w\"") {
            let (control, stocks) = split(&shape(&world), spec)?;
            let mut more = world.clone();
            for (n, lots) in more.state.sites.values_mut().flat_map(|s| s.lots.values_mut()).enumerate() {
                lots[0].qty += 1 + n as i64 % 3;
            }
            let (_, raised) = split(&shape(&more), spec)?;
            for (step, _, units) in &next {
                let (mut poor, mut rich) = (world.clone(), more.clone());
                let low = play(&mut poor, step).and_then(|_| split(&shape(&poor), spec));
                let high = play(&mut rich, step).and_then(|n| Ok((n, split(&shape(&rich), spec)?)));
                richer += 1;
                let same = match (&low, &high) {
                    (Ok((c, a)), Ok((n, (d, b)))) => {
                        let gap = |r: &String| raised.get(r).unwrap_or(&0) - stocks.get(r).unwrap_or(&0);
                        let keys = a.keys().chain(b.keys()).chain(raised.keys());
                        n == units
                            && c == d
                            && keys.into_iter().all(|r| b.get(r).unwrap_or(&0) - a.get(r).unwrap_or(&0) == gap(r))
                    }
                    _ => false,
                };
                if !same && bad.len() < 5 {
                    bad.push(format!("monotonicity fails for {step:?} at {control}"));
                }
            }
        }
        if known.len() >= limit {
            return Err(format!("more than {limit} shapes"));
        }
        let expand = is_plain || !name.contains("\"w\"");
        known.insert(name, next.clone());
        for (step, _, _) in next.iter().filter(|_| expand) {
            let mut to = world.clone();
            play(&mut to, step).expect("accepted a moment ago");
            saturate(&mut to, k);
            frontier.push_back(to);
        }
    }
    Ok((pairs, richer, bad))
}

/// Test, not prove, the lemma behind dominating and drifting lassos: run
/// the cycle beside a twin that enters it with more of every free stock, of
/// any grade where grades do not matter, and with more of a piece already
/// carried over. After every tick the twin must hold at least as much, and otherwise
/// be the same. With `every` the twin gets more of all stocks, poor ones,
/// which where grades matter must make a difference.
///
/// Returns the ticks compared and the first difference, if any.
pub fn twin(spec: &WorldSpec, lasso: &Lasso, ticks: i64, seed: u64, every: bool) -> Res<(i64, Option<String>)> {
    let free = if every { spec.resources.keys().map(|r| (r.clone(), None)).collect() } else { free_stocks(spec) };
    let mut rng = crate::worlds::Rng(seed);
    let mut poor = World::new(spec.clone())?;
    for step in &lasso.prefix {
        play(&mut poor, step).map_err(|e| format!("prefix refused: {e}"))?;
    }
    let mut rich = poor.clone();
    for (name, limits) in &spec.sites {
        let site = rich.state.sites.get_mut(name).expect("site");
        for (resource, grade) in &free {
            let grade = grade.unwrap_or(if every { 0 } else { rng.range(0, 1000) });
            let lot = crate::kernel::Lot { id: u64::MAX, qty: rng.range(1, 9), grade, origin: 0 };
            // In front, so that it is what the next batch takes.
            site.lots.entry(resource.clone()).or_default().insert(0, lot);
        }
        for recipe in &limits.authorized {
            let r = &spec.recipes[recipe];
            for product in r.outputs.keys().filter(|p| r.yield_ppm < PPM && (r.exports || free.contains_key(*p))) {
                let owed = site.yield_carry.entry(format!("{recipe}/{product}")).or_default();
                *owed = rng.range(*owed, PPM - 1);
            }
        }
    }
    let mut compared = 0;
    for step in lasso.cycle.iter().cycle() {
        play(&mut poor, step).map_err(|e| format!("the schedule itself is refused: {e}"))?;
        if let Err(why) = play(&mut rich, step) {
            return Ok((compared, Some(format!("tick {}: the twin refuses: {why}", poor.state.tick))));
        }
        if *step != Move::Wait {
            continue;
        }
        let apart = |world: &World| -> Res<(Value, BTreeMap<String, i64>)> {
            let (mut rest, stocks) = split_free(&shape(world), &free)?;
            split_carry(&mut rest, spec, &free);
            // The grade of what went into a job is of no consequence if its
            // product has the top grade in any case.
            for job in rest["jobs"].as_array_mut().expect("jobs") {
                let r = &spec.recipes[job["recipe"].as_str().expect("recipe")];
                if r.grade_delta >= r.max_grade {
                    job["input_grade"] = json!(0);
                }
            }
            Ok((rest, stocks))
        };
        let ((low, less), (high, more)) = (apart(&poor)?, apart(&rich)?);
        compared += 1;
        if low != high || less.iter().any(|(k, n)| more.get(k).unwrap_or(&0) < n) || exported(&poor) > exported(&rich) {
            return Ok((compared, Some(format!("tick {}: the twin differs", poor.state.tick))));
        }
        if compared >= ticks {
            break;
        }
    }
    Ok((compared, None))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    /// `SUSTAINABLE`, `UNSUSTAINABLE` or `UNDECIDED`.
    pub verdict: String,
    pub plain: bool,
    pub k: i64,
    pub states: usize,
    pub edges: usize,
    /// Shapes in which some stock counts as "any amount".
    pub saturated: usize,
    /// SHA-256 over the sorted shapes, one per line.
    pub digest: String,
    /// For `UNSUSTAINABLE`: no schedule exports more than this.
    pub most_units: Option<i64>,
    /// Whether `most_units` is attained (no shape was saturated).
    pub attained: bool,
    pub lasso: Option<Lasso>,
    pub proof: Option<Proof>,
    pub note: String,
}

struct Graph {
    edges: Vec<(u32, u32, i64, Move)>,
    out: Vec<Vec<u32>>,
}

impl Graph {
    /// Strongly connected components among the nodes `keep` allows; numbered
    /// so that every edge goes to a component with a number no larger.
    fn components(&self, keep: &dyn Fn(u32) -> bool) -> Vec<u32> {
        const NONE: u32 = u32::MAX;
        let n = self.out.len();
        let (mut index, mut low, mut comp) = (vec![NONE; n], vec![0u32; n], vec![NONE; n]);
        let (mut stack, mut counter, mut found) = (vec![], 0u32, 0u32);
        for root in (0..n as u32).filter(|v| keep(*v)) {
            if index[root as usize] != NONE {
                continue;
            }
            let mut work = vec![(root, 0usize)];
            while let Some(&mut (v, ref mut next)) = work.last_mut() {
                let vi = v as usize;
                if *next == 0 {
                    (index[vi], low[vi]) = (counter, counter);
                    counter += 1;
                    stack.push(v);
                }
                if let Some(e) = self.out[vi].get(*next) {
                    *next += 1;
                    let w = self.edges[*e as usize].1;
                    let wi = w as usize;
                    if !keep(w) {
                    } else if index[wi] == NONE {
                        work.push((w, 0));
                    } else if comp[wi] == NONE {
                        low[vi] = low[vi].min(index[wi]);
                    }
                    continue;
                }
                work.pop();
                if let Some((parent, _)) = work.last() {
                    let p = *parent as usize;
                    low[p] = low[p].min(low[vi]);
                }
                if low[vi] == index[vi] {
                    while let Some(w) = stack.pop() {
                        comp[w as usize] = found;
                        if w == v {
                            break;
                        }
                    }
                    found += 1;
                }
            }
        }
        comp
    }

    /// Shortest path of moves from `from` to `to` through allowed nodes.
    fn path(&self, from: u32, to: u32, keep: &dyn Fn(u32) -> bool) -> Option<Vec<Move>> {
        let mut via: HashMap<u32, u32> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        while let Some(v) = queue.pop_front() {
            if v == to {
                let (mut at, mut steps) = (to, vec![]);
                while at != from {
                    let e = &self.edges[via[&at] as usize];
                    steps.push(e.3.clone());
                    at = e.0;
                }
                steps.reverse();
                return Some(steps);
            }
            for e in &self.out[v as usize] {
                let w = self.edges[*e as usize].1;
                if keep(w) && w != from && !via.contains_key(&w) {
                    via.insert(w, *e);
                    queue.push_back(w);
                }
            }
        }
        None
    }

    /// A lasso through an exporting edge inside one component, if any.
    fn lassos<'a>(&'a self, comp: &'a [u32], keep: &'a dyn Fn(u32) -> bool) -> impl Iterator<Item = Lasso> + 'a {
        const NONE: u32 = u32::MAX;
        let turning = self
            .edges
            .iter()
            .filter(move |e| e.2 > 0 && comp[e.0 as usize] != NONE && comp[e.0 as usize] == comp[e.1 as usize]);
        turning.filter_map(move |e| {
            let inside = |v: u32| keep(v) && comp[v as usize] == comp[e.0 as usize];
            let prefix = self.path(0, e.0, keep)?;
            let back = self.path(e.1, e.0, &inside)?;
            Some(Lasso { kind: String::new(), prefix, cycle: [vec![e.3.clone()], back].concat() })
        })
    }
}

/// Decide, as far as `k` allows, whether a calm world can export for ever.
pub fn analyse(spec: &WorldSpec, k: i64, limit: usize) -> Res<Analysis> {
    let is_plain = plain(spec).is_ok();
    let first = World::new(spec.clone())?;
    if !spec.hidden.disturbances.is_empty() {
        return Err("only calm worlds are analysed".into());
    }
    if saturate(&mut first.clone(), k).0 {
        return Err("k must exceed every initial stock".into());
    }
    // Per shape: is any stock "any amount"; is one that a recipe consumes.
    let (mut over, mut fed) = (vec![false], vec![false]);
    let mut names = vec![shape(&first).to_string()];
    let mut known: HashMap<String, u32> = HashMap::from([(names[0].clone(), 0)]);
    let mut graph = Graph { edges: vec![], out: vec![vec![]] };
    let mut frontier = VecDeque::from([(0u32, first)]);
    let mut complete = true;
    while let Some((at, world)) = frontier.pop_front() {
        // Outside a plain world "any amount" is not sound: stop there instead.
        if over[at as usize] && !is_plain {
            continue;
        }
        for step in moves(&world) {
            let mut next = world.clone();
            let Ok(units) = play(&mut next, &step) else { continue };
            let saturated = saturate(&mut next, k);
            let name = shape(&next).to_string();
            let to = match known.get(&name) {
                Some(to) => *to,
                None => {
                    if names.len() >= limit {
                        complete = false;
                        continue;
                    }
                    let to = names.len() as u32;
                    known.insert(name.clone(), to);
                    names.push(name);
                    over.push(saturated.0);
                    fed.push(saturated.1);
                    graph.out.push(vec![]);
                    frontier.push_back((to, next));
                    to
                }
            };
            graph.out[at as usize].push(graph.edges.len() as u32);
            graph.edges.push((at, to, units, step));
        }
    }
    let mut sorted: Vec<&str> = names.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    let mut result = Analysis {
        verdict: "UNDECIDED".into(),
        plain: is_plain,
        k,
        states: names.len(),
        edges: graph.edges.len(),
        saturated: over.iter().filter(|x| **x).count(),
        digest: sha(sorted.join("\n").as_bytes()),
        most_units: None,
        attained: false,
        lasso: None,
        proof: None,
        note: String::new(),
    };
    // 1. A cycle among shapes that are exactly what they say.
    let exact = |v: u32| !over[v as usize];
    let comp = graph.components(&exact);
    if let Some(mut lasso) = graph.lassos(&comp, &exact).next() {
        lasso.kind = "exact".into();
        result.proof = Some(check_lasso(spec, &lasso, 3).map_err(|e| format!("internal: exact lasso rejected: {e}"))?);
        result.lasso = Some(lasso);
        result.verdict = "SUSTAINABLE".into();
        return Ok(result);
    }
    if !is_plain {
        result.note = format!("not plain, and no exact lasso among shapes with stocks under {k}");
        return Ok(result);
    }
    if !complete {
        result.note = format!("more than {limit} shapes");
        return Ok(result);
    }
    // 2. A cycle on which only stocks that nothing consumes are beyond count:
    //    those cannot matter, so the cycle closes with them growing.
    let idle = |v: u32| !fed[v as usize];
    let comp = graph.components(&idle);
    if let Some(mut lasso) = graph.lassos(&comp, &idle).next() {
        lasso.kind = "dominating".into();
        result.proof =
            Some(check_lasso(spec, &lasso, 3).map_err(|e| format!("internal: idle-stock lasso rejected: {e}"))?);
        result.lasso = Some(lasso);
        result.verdict = "SUSTAINABLE".into();
        return Ok(result);
    }
    // 3. With "any amount" the graph covers every schedule.
    let all = |_: u32| true;
    let comp = graph.components(&all);
    let mut tried = 0;
    for mut lasso in graph.lassos(&comp, &all).take(64) {
        tried += 1;
        lasso.kind = "dominating".into();
        if let Ok(proof) = check_lasso(spec, &lasso, 3) {
            result.proof = Some(proof);
            result.lasso = Some(lasso);
            result.verdict = "SUSTAINABLE".into();
            return Ok(result);
        }
    }
    if tried > 0 {
        result.note = format!("{tried} cycles through saturated shapes did not close when replayed");
        return Ok(result);
    }
    // 4. No exporting cycle at all: every schedule exports finitely often.
    let mut best = vec![0i64; comp.iter().max().map_or(0, |c| *c as usize + 1)];
    let mut order: Vec<&(u32, u32, i64, Move)> = graph.edges.iter().collect();
    order.sort_by_key(|e| comp[e.0 as usize]);
    for e in order {
        let (from, to) = (comp[e.0 as usize] as usize, comp[e.1 as usize] as usize);
        best[from] = best[from].max(best[to] + e.2);
    }
    result.verdict = "UNSUSTAINABLE".into();
    result.most_units = Some(best[comp[0] as usize]);
    result.attained = result.saturated == 0;
    Ok(result)
}

/// A workbench: one kind of machine that digs, builds and tests its
/// successor, scraps its predecessor and serves, on a reserve that seeps back.
#[derive(Clone, Copy, Debug)]
pub struct Bench {
    pub life: i64,
    /// Pieces of ore in one machine.
    pub mass: i64,
    pub regen: i64,
    pub space: i64,
    pub stock: i64,
    /// Ore in the ground at the start, and the most it can hold.
    pub reserve: i64,
    /// Digging also brings up slag, which nothing uses.
    pub slag: bool,
    /// Dug ore is of grade 800 and customers want 900.
    pub graded: bool,
    /// At most one service is started in any three ticks.
    pub rationed: bool,
    /// Energy one dig takes; the machine gives one unit per tick.
    pub dig_energy: i64,
}

impl Default for Bench {
    fn default() -> Self {
        Bench {
            life: 12,
            mass: 3,
            regen: 1,
            space: 2,
            stock: 0,
            reserve: 4,
            slag: false,
            graded: false,
            rationed: false,
            dig_energy: 1,
        }
    }
}

pub fn bench(b: Bench) -> WorldSpec {
    let amounts = |items: &[(&str, i64)]| -> Amounts { items.iter().map(|(r, n)| (r.to_string(), *n)).collect() };
    let step =
        |effect: Effect, inputs: &[(&str, i64)], outputs: &[(&str, i64)], energy: i64, duration: i64| RecipeSpec {
            effect,
            inputs: amounts(inputs),
            min_grade: 0,
            extracts: Amounts::new(),
            outputs: amounts(outputs),
            exports: false,
            waste_g: 0,
            uses: vec![Use { capability: "work".into(), min_precision: 0, wear: 1, sets_grade: false }],
            energy,
            releases: 0,
            duration,
            yield_ppm: PPM,
            grade_delta: 0,
            max_grade: 1000,
            occupies: Amounts::new(),
        };
    let rig = || Effect::Build { kind: "rig".into() };
    let mut dig = step(Effect::Transform, &[], &[("ore", 2)], b.dig_energy, 1);
    dig.extracts = amounts(&[("ore", 2)]);
    if b.slag {
        (dig.extracts, dig.outputs) = (amounts(&[("ore", 3)]), amounts(&[("ore", 2), ("slag", 1)]));
    }
    let mut serve = step(Effect::Transform, &[("ore", 1)], &[("good", 1)], 1, 1);
    serve.exports = true;
    if b.graded {
        (dig.grade_delta, serve.min_grade) = (-200, 900);
    }
    let mut scrap = step(Effect::Scrap { kind: "rig".into() }, &[], &[("ore", b.mass - 1)], 0, 1);
    scrap.waste_g = 1000;
    if b.graded {
        // Otherwise scrapping a machine built of poor ore would yield good ore.
        scrap.grade_delta = -200;
    }
    let recipes: BTreeMap<String, RecipeSpec> = [
        ("dig", dig),
        ("build", step(rig(), &[("ore", b.mass)], &[], 2, 2)),
        ("commission", step(Effect::Commission { kind: "rig".into() }, &[], &[], 0, 1)),
        ("scrap", scrap),
        ("serve", serve),
    ]
    .map(|(n, r)| (n.to_string(), r))
    .into();
    let kind = KindSpec {
        mass_g: b.mass * 1000,
        space: 1,
        slots: 1,
        life: b.life,
        fatigue: 1,
        ageing: 1,
        capabilities: ["work".to_string()].into(),
        generates: 1,
        stores: 0,
        haul_g: 0,
        axes: BTreeMap::new(),
        provides: Amounts::new(),
    };
    let mut budgets = BTreeMap::new();
    if b.rationed {
        budgets.insert("start/serve".to_string(), BudgetSpec { limit: 1, period: 3 });
    }
    let site = SiteSpec {
        space: b.space,
        energy: 2,
        energy_store: b.dig_energy.max(3),
        energy_inflow: 1,
        reserves: [("ore".to_string(), ReserveSpec { amount: b.reserve, capacity: b.reserve, regen: b.regen })].into(),
        inventory: amounts(&[("ore", b.stock)]),
        inventory_grade: 1000,
        assets: vec![SeedAsset { kind: "rig".into(), precision: 1000 }],
        authorized: recipes.keys().cloned().collect(),
        infrastructure: Amounts::new(),
        budgets,
    };
    WorldSpec {
        schema: SCHEMA.into(),
        name: format!("bench-l{}-m{}-r{}", b.life, b.mass, b.regen),
        epoch: 1,
        resources: ["ore", "good", "slag"]
            .map(|n| (n.to_string(), ResourceSpec { unit: "kg".into(), mass_g: 1000, energy: 0 }))
            .into(),
        kinds: [("rig".to_string(), kind)].into(),
        recipes,
        sites: [("bench".to_string(), site)].into(),
        links: vec![],
        hidden: Hidden::default(),
    }
}

/// The machine shop or the process plant with every life scaled to `life` per
/// cent, what its energy source gives to `power`, and the share of good pieces
/// in every step that is not an export to `good`.
pub fn scaled(base: &str, life: i64, power: i64, good: i64) -> Res<WorldSpec> {
    let mut spec = match base {
        "shop" => crate::worlds::machine_shop(crate::worlds::Shop::default()),
        "plant" => crate::plant::process_plant(crate::plant::Plant::default()),
        other => return Err(format!("no such world: {other}")),
    };
    spec.name = format!("{base}-l{life:03}-p{power:03}-y{good:03}");
    for kind in spec.kinds.values_mut() {
        kind.life = (kind.life * life / 100).max(1);
        kind.fatigue = (kind.life / 6).max(1);
        kind.generates = kind.generates * power / 100;
    }
    for recipe in spec.recipes.values_mut() {
        recipe.releases = recipe.releases * power / 100;
        if recipe.effect == Effect::Transform && !recipe.exports {
            recipe.yield_ppm = recipe.yield_ppm * good / 100;
        }
    }
    Ok(spec)
}

/// Named sets of worlds: `dev` for building the method, `grid` and `cases`
/// for round 54; `lean`, `shop` and `plant` for round 56.
pub fn worlds(set: &str) -> Res<Vec<(String, WorldSpec)>> {
    let d = Bench::default();
    let grid = |lives: &[i64], masses: &[i64], regens: &[i64], spaces: &[i64]| -> Vec<(String, WorldSpec)> {
        let mut out = vec![];
        for life in lives {
            for mass in masses {
                for regen in regens {
                    for space in spaces {
                        let b = Bench { life: *life, mass: *mass, regen: *regen, space: *space, ..d };
                        out.push((format!("l{life:02}-m{mass}-r{regen}-s{space}"), bench(b)));
                    }
                }
            }
        }
        out
    };
    match set {
        "dev" => Ok([grid(&[7, 11, 15], &[3, 4], &[1], &[2]), grid(&[7, 11], &[3, 4], &[1], &[3])].concat()),
        // Three machines side by side: the number of shapes grows too fast
        // beyond a life of 12 for the reference to recompute.
        "grid" => Ok([
            grid(&(6..=16).collect::<Vec<_>>(), &[2, 3, 4, 5], &[1, 2], &[2]),
            grid(&(6..=12).collect::<Vec<_>>(), &[2, 3, 4, 5], &[1, 2], &[3]),
        ]
        .concat()),
        "cases" => Ok(vec![
            ("base".into(), bench(d)),
            ("slag".into(), bench(Bench { slag: true, ..d })),
            ("graded".into(), bench(Bench { graded: true, stock: 6, ..d })),
            ("plain-twin".into(), bench(Bench { stock: 6, ..d })),
            ("rationed".into(), bench(Bench { rationed: true, ..d })),
            ("hoard".into(), bench(Bench { regen: 0, stock: 4, ..d })),
            ("deep".into(), bench(Bench { regen: 0, reserve: 4_000, ..d })),
        ]),
        "lean" => Ok([3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]
            .iter()
            .flat_map(|life| [1, 2, 3, 4, 5, 6, 8].map(|e| (*life, e)))
            .map(|(life, e)| (format!("l{life:02}-e{e}"), bench(Bench { life, dig_energy: e, ..d })))
            .collect()),
        // Points looked at while the method was built, for a dry run.
        "shop-seen" | "plant-seen" | "drift" => {
            let points: &[(i64, i64, i64)] = match set {
                "shop-seen" => &[(100, 100, 100), (50, 100, 100), (100, 100, 80), (8, 100, 100), (100, 100, 30)],
                "plant-seen" => &[(100, 100, 100), (50, 60, 100), (25, 100, 100), (100, 20, 100), (20, 60, 100)],
                _ => &[(100, 100, 90)],
            };
            let base = if set == "plant-seen" { "plant" } else { "shop" };
            points.iter().map(|(l, p, y)| scaled(base, *l, *p, *y).map(|spec| (spec.name.clone(), spec))).collect()
        }
        "shop" | "plant" => {
            let lives = [5, 7, 9, 11, 13, 16, 19, 23, 27, 32, 37, 42, 48, 55, 65, 75, 90];
            let steps: &[i64] = if set == "shop" {
                &[25, 35, 45, 55, 65, 75, 85, 90, 95, 100]
            } else {
                &[12, 23, 27, 33, 37, 43, 47, 53, 57, 63, 75, 90]
            };
            let mut out = vec![];
            for life in lives {
                for step in steps {
                    let (power, good) = if set == "shop" { (100, *step) } else { (*step, 100) };
                    let spec = scaled(set, life, power, good)?;
                    out.push((spec.name.clone(), spec));
                }
            }
            Ok(out)
        }
        other => Err(format!("unknown set of worlds: {other}")),
    }
}
