// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A scheduler whose only purpose is to come back to where it was.
//!
//! The planner of the experiments repairs a machine when it is worn and
//! replaces it when it is tired, each in its own time; its states never
//! repeat. This one renews the whole fleet on a fixed round, machine by
//! machine, serves a fixed number of batches, makes exactly what that takes,
//! and then waits for the round to end. If two rounds end in the same shape
//! (with no less of the stocks that only count as numbers), the rounds
//! between them are a lasso, and `sustain::check_lasso` is the proof. The
//! scheduler itself is trusted with nothing.

use crate::kernel::{AssetStatus, World};
use crate::spec::*;
use crate::sustain::{fell, free_stocks, play, shape, split_carry, split_free, Lasso, Move};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Round {
    pub site: String,
    pub service: String,
    /// Batches served per round.
    pub serves: i64,
    /// Kinds in the order they are renewed, with how many of each to keep.
    pub fleet: Vec<(String, i64)>,
    /// Length of a round in ticks; a multiple of the ageing epoch.
    pub period: i64,
    /// Burn fuel when the store falls below this.
    pub energy_floor: i64,
    /// Repair a machine when its health is below this share of a new one's,
    /// in percent; 0 means machines are only ever replaced.
    #[serde(default)]
    pub mend_pct: i64,
}

#[derive(Clone, Debug)]
enum Goal {
    Build(String),
    Commission(String),
    Scrap(String),
    Serve,
}

struct Driver<'a> {
    world: World,
    round: &'a Round,
    steps: Vec<Move>,
}

impl Driver<'_> {
    fn recipe(&self, pick: impl Fn(&Effect) -> bool) -> Option<String> {
        let allowed = &self.world.spec.sites[&self.round.site].authorized;
        allowed.iter().find(|name| pick(&self.world.spec.recipes[*name].effect)).cloned()
    }

    fn go(&mut self, step: Move) -> bool {
        let done = play(&mut self.world, &step).is_ok();
        if done {
            self.steps.push(step);
        }
        done
    }

    /// Ranks of free machines for each use of a recipe, oldest first.
    fn crew(&self, recipe: &RecipeSpec, target: Option<usize>) -> Option<Vec<usize>> {
        let s = &self.world.state;
        let mut crew: Vec<usize> = vec![];
        for u in &recipe.uses {
            let free = s.assets.iter().enumerate().find(|(rank, (id, a))| {
                let kind = &self.world.spec.kinds[&a.kind];
                a.site == self.round.site
                    && a.status == AssetStatus::Available
                    && kind.capabilities.contains(&u.capability)
                    && a.precision >= u.min_precision
                    && s.load(**id) < kind.slots
                    && !s.jobs.values().any(|j| j.target == Some(**id))
                    && !crew.contains(rank)
                    && target != Some(*rank)
            });
            crew.push(free?.0);
        }
        Some(crew)
    }

    /// Units of a resource that running jobs will add to the stock.
    fn coming(&self, resource: &str) -> i64 {
        let made = |recipe: &str| self.world.spec.recipes[recipe].outputs.get(resource).copied().unwrap_or(0);
        self.world
            .state
            .jobs
            .values()
            .filter(|j| !self.world.spec.recipes[&j.recipe].exports)
            .map(|j| made(&j.recipe))
            .sum()
    }

    /// Start `name` now if possible; otherwise start one thing it is waiting
    /// for, if that is possible. Returns whether `name` itself started.
    fn attempt(&mut self, name: &str, target: Option<usize>, asked: &mut BTreeSet<String>) -> bool {
        let spec = self.world.spec.clone();
        let (recipe, site) = (&spec.recipes[name], self.round.site.clone());
        if !asked.insert(name.to_string()) {
            return false;
        }
        for (resource, n) in &recipe.inputs {
            let have = self.world.state.stock(&site, resource, recipe.min_grade);
            if have >= *n {
                continue;
            }
            if have + self.coming(resource) < *n {
                // Prefer a source whose own inputs are at hand.
                let sources: Vec<&String> = spec.sites[&site]
                    .authorized
                    .iter()
                    .filter(|r| {
                        let x = &spec.recipes[*r];
                        x.effect == Effect::Transform && !x.exports && x.outputs.get(resource).is_some_and(|q| *q > 0)
                    })
                    .collect();
                let ready = |r: &&&String| {
                    spec.recipes[**r]
                        .inputs
                        .iter()
                        .all(|(i, q)| self.world.state.stock(&site, i, spec.recipes[**r].min_grade) >= *q)
                };
                let order: Vec<String> = sources
                    .iter()
                    .filter(ready)
                    .chain(sources.iter().filter(|r| !ready(r)))
                    .map(|r| (**r).clone())
                    .collect();
                for source in order {
                    if self.attempt(&source, None, asked) {
                        break;
                    }
                }
            }
            return false;
        }
        let Some(tools) = self.crew(recipe, target) else { return false };
        self.go(Move::Start { site, recipe: name.to_string(), tools, target })
    }

    /// The oldest or newest machine of a kind in a state, busy or not: the
    /// oldest must be the one scrapped, even if that means waiting for it.
    fn rank(&self, kind: &str, status: AssetStatus, newest: bool) -> Option<usize> {
        let mut found = self
            .world
            .state
            .assets
            .iter()
            .enumerate()
            .filter(|(_, (_, a))| a.kind == kind && a.status == status && a.site == self.round.site);
        if newest { found.next_back() } else { found.next() }.map(|(rank, _)| rank)
    }

    /// Start one repair that is due and possible.
    fn mend(&mut self) {
        let spec = self.world.spec.clone();
        let due: Vec<(usize, String)> = (self.world.state.assets.values().enumerate())
            .filter(|(_, a)| a.status == AssetStatus::Failed || a.status == AssetStatus::Available)
            .filter(|(_, a)| a.health * 100 < self.round.mend_pct * spec.kinds[&a.kind].life)
            .map(|(rank, a)| (rank, a.kind.clone()))
            .collect();
        for (rank, kind) in due {
            let repair = self.recipe(|e| matches!(e, Effect::Repair { kind: k, .. } if *k == kind));
            if repair.is_some_and(|r| self.attempt(&r, Some(rank), &mut BTreeSet::new())) {
                return;
            }
        }
    }

    /// One round: returns false if it could not be finished in time.
    fn round(&mut self) -> bool {
        let spec = self.world.spec.clone();
        let mut goals = vec![];
        for (kind, count) in &self.round.fleet {
            for _ in 0..*count {
                goals.extend([Goal::Build(kind.clone()), Goal::Commission(kind.clone()), Goal::Scrap(kind.clone())]);
            }
        }
        // Service is spread between the renewals.
        let gap = (goals.len() as i64 / self.round.serves.max(1)).max(1) as usize;
        let mut list = vec![];
        let mut owed = self.round.serves;
        for (i, goal) in goals.into_iter().enumerate() {
            list.push(goal);
            if (i + 1) % gap == 0 && owed > 0 {
                list.push(Goal::Serve);
                owed -= 1;
            }
        }
        list.extend((0..owed).map(|_| Goal::Serve));
        let end = (self.world.state.tick / self.round.period + 1) * self.round.period;
        let burn = self.recipe(|_| true).and_then(|_| {
            spec.sites[&self.round.site].authorized.iter().find(|r| spec.recipes[*r].releases > 0).cloned()
        });
        let mut next = 0;
        while self.world.state.tick < end {
            if let Some(burn) = &burn {
                let low = self.world.state.sites[&self.round.site].energy < self.round.energy_floor;
                let burning = self.world.state.jobs.values().any(|j| j.recipe == *burn);
                if low && !burning {
                    self.attempt(burn, None, &mut BTreeSet::new());
                }
            }
            if self.round.mend_pct > 0 {
                self.mend();
            }
            while next < list.len() {
                let mut asked = BTreeSet::new();
                let started = match &list[next] {
                    Goal::Serve => self.attempt(&self.round.service.clone(), None, &mut asked),
                    Goal::Build(kind) => match self.recipe(|e| *e == Effect::Build { kind: kind.clone() }) {
                        Some(r) => self.attempt(&r, None, &mut asked),
                        None => return false,
                    },
                    Goal::Commission(kind) => {
                        let target = self.rank(kind, AssetStatus::Uncommissioned, true);
                        match (self.recipe(|e| *e == Effect::Commission { kind: kind.clone() }), target) {
                            (Some(r), Some(t)) => self.attempt(&r, Some(t), &mut asked),
                            _ => false,
                        }
                    }
                    Goal::Scrap(kind) => {
                        // Only once the successor is in service.
                        let live = self
                            .world
                            .state
                            .assets
                            .values()
                            .filter(|a| a.kind == *kind && a.status == AssetStatus::Available);
                        let wanted = self.round.fleet.iter().find(|(k, _)| k == kind).map_or(0, |(_, n)| *n);
                        let target = if live.count() as i64 > wanted {
                            self.rank(kind, AssetStatus::Available, false)
                        } else {
                            None
                        };
                        match (self.recipe(|e| *e == Effect::Scrap { kind: kind.clone() }), target) {
                            (Some(r), Some(t)) => self.attempt(&r, Some(t), &mut asked),
                            _ => false,
                        }
                    }
                };
                if !started {
                    break;
                }
                next += 1;
            }
            if !self.go(Move::Wait) {
                return false;
            }
        }
        next == list.len() && self.world.state.jobs.is_empty()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Found {
    pub lasso: Option<Lasso>,
    pub rounds_run: i64,
    /// Rounds before the cycle, and rounds in it.
    pub rounds_before: i64,
    pub rounds_in_cycle: i64,
    pub note: String,
}

/// Run rounds until two of them end alike, or give up. With `careless`, take
/// the first pair whose stocks did not fall though some carried fraction of a
/// stock did and nothing makes up for it: the lasso that must be refused.
pub fn search(spec: &WorldSpec, round: &Round, most: i64, careless: bool) -> Result<Found, String> {
    if round.period % spec.epoch != 0 {
        return Err("a round must be a whole number of ageing epochs".into());
    }
    let free = free_stocks(spec);
    let mut driver = Driver { world: World::new(spec.clone())?, round, steps: vec![] };
    type Numbers = std::collections::BTreeMap<String, i64>;
    let mut ends: Vec<(serde_json::Value, Numbers, Numbers, usize)> = vec![];
    let none = |rounds_run, note: String| Found { lasso: None, rounds_run, rounds_before: 0, rounds_in_cycle: 0, note };
    for n in 1..=most {
        if !driver.round() {
            return Ok(none(n, format!("round {n} could not be completed at tick {}", driver.world.state.tick)));
        }
        let Ok((mut rest, stocks)) = split_free(&shape(&driver.world), &free) else { continue };
        let carry = split_carry(&mut rest, spec, &free);
        let alike = ends.iter().position(|(other, had, owed, _)| {
            let grown = |k: &String| stocks.get(k).unwrap_or(&0) - had.get(k).unwrap_or(&0);
            *other == rest
                && had.keys().all(|k| grown(k) >= 0)
                && fell(spec, owed, &carry).iter().all(|(k, n)| grown(k) >= *n) != careless
        });
        if let Some(i) = alike {
            let (_, had, owed, at) = &ends[i];
            let at = *at;
            let kind = if *owed != carry {
                "drifting"
            } else if *had == stocks {
                "exact"
            } else {
                "dominating"
            };
            let lasso =
                Lasso { kind: kind.into(), prefix: driver.steps[..at].to_vec(), cycle: driver.steps[at..].to_vec() };
            return Ok(Found {
                lasso: Some(lasso),
                rounds_run: n,
                rounds_before: i as i64 + 1,
                rounds_in_cycle: n - i as i64 - 1,
                note: String::new(),
            });
        }
        ends.push((rest, stocks, carry, driver.steps.len()));
    }
    Ok(none(most, format!("no two of {most} rounds ended alike")))
}
