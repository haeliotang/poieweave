// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the kernel would otherwise find by looking through the whole world:
//! who holds a machine, what stands at a site, what happens next. Everything
//! here follows from the state and the specification; nothing is serialized,
//! compared or hashed, and `invariants::audit` derives it anew each time.

use crate::kernel::{Asset, AssetStatus, Job, Shipment, State};
use crate::spec::WorldSpec;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// The part that follows from the specification alone.
#[derive(Debug, Default)]
struct Plan {
    site: HashMap<String, usize>,
    /// First link between two sites, by place in the specification.
    road: HashMap<(usize, usize), usize>,
    /// Links at a site, in order of the specification.
    roads_at: Vec<Vec<usize>>,
    periods: BTreeSet<i64>,
    metered: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Here {
    assets: BTreeSet<u64>,
    jobs: BTreeSet<u64>,
    inbound: BTreeSet<u64>,
    outbound: BTreeSet<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Index {
    plan: Option<Arc<Plan>>,
    here: Vec<Here>,
    /// Energy the machines at a site make per tick and can hold, until one of
    /// them comes, goes, fails or is repaired.
    supply: Vec<Option<(i64, i64)>>,
    held: HashMap<u64, i64>,
    targets: BTreeSet<u64>,
    ends: BTreeSet<(i64, u64)>,
    arrivals: BTreeSet<(i64, u64)>,
    conditioned: BTreeSet<String>,
}

/// Two states are equal whether or not one of them is indexed.
impl PartialEq for Index {
    fn eq(&self, _: &Index) -> bool {
        true
    }
}

impl Index {
    pub fn of(s: &State, spec: &WorldSpec) -> Index {
        let site: HashMap<String, usize> = spec.sites.keys().cloned().enumerate().map(|(i, s)| (s, i)).collect();
        let (mut road, mut roads_at) = (HashMap::new(), vec![vec![]; site.len()]);
        for (i, l) in spec.links.iter().enumerate() {
            let (a, b) = (site[&l.from], site[&l.to]);
            road.entry((a, b)).or_insert(i);
            roads_at[a].push(i);
            if a != b {
                roads_at[b].push(i);
            }
        }
        let renewed = |x: &crate::spec::SiteSpec| x.budgets.values().any(|b| b.period > 0);
        let plan = Plan {
            periods: spec
                .sites
                .values()
                .flat_map(|x| x.budgets.values())
                .map(|b| b.period)
                .filter(|p| *p > 0)
                .collect(),
            metered: spec.sites.iter().filter(|(_, x)| renewed(x)).map(|(n, _)| n.clone()).collect(),
            road,
            roads_at,
            site,
        };
        let size = plan.site.len();
        let mut out = Index {
            plan: Some(plan.into()),
            here: vec![Here::default(); size],
            supply: vec![None; size],
            conditioned: s.sites.iter().filter(|(_, x)| !x.conditions.is_empty()).map(|(n, _)| n.clone()).collect(),
            ..Default::default()
        };
        s.assets.iter().for_each(|(id, a)| out.asset_in(*id, a));
        s.jobs.iter().for_each(|(id, j)| out.job_in(*id, j));
        s.shipments.iter().for_each(|(id, x)| out.trip_in(*id, x));
        out
    }

    /// Whether this is the index of a world rather than of a loose state.
    pub fn live(&self) -> bool {
        self.plan.is_some()
    }

    /// Whether two indexes say the same of the same state.
    pub fn agrees(&self, other: &Index) -> bool {
        let count = |x: &Index| x.held.iter().filter(|(_, n)| **n != 0).map(|(i, n)| (*i, *n)).collect::<BTreeSet<_>>();
        self.here == other.here
            && count(self) == count(other)
            && self.targets == other.targets
            && self.ends == other.ends
            && self.arrivals == other.arrivals
            && self.conditioned == other.conditioned
    }

    fn at(&self, site: &str) -> Option<usize> {
        self.plan.as_ref()?.site.get(site).copied()
    }

    pub fn asset_in(&mut self, id: u64, a: &Asset) {
        if let Some(i) = self.at(&a.site) {
            self.here[i].assets.insert(id);
            self.supply[i] = None;
        }
    }

    pub fn asset_out(&mut self, id: u64, site: &str) {
        if let Some(i) = self.at(site) {
            self.here[i].assets.remove(&id);
            self.supply[i] = None;
        }
    }

    /// A machine at a site began or ceased to work.
    pub fn changed(&mut self, site: &str) {
        if let Some(i) = self.at(site) {
            self.supply[i] = None;
        }
    }

    pub fn job_in(&mut self, id: u64, j: &Job) {
        let Some(i) = self.at(&j.site) else { return };
        self.here[i].jobs.insert(id);
        self.ends.insert((j.end, id));
        self.targets.extend(j.target);
        for asset in holds(j) {
            *self.held.entry(asset).or_default() += 1;
        }
    }

    pub fn job_out(&mut self, id: u64, j: &Job) {
        let Some(i) = self.at(&j.site) else { return };
        self.here[i].jobs.remove(&id);
        self.ends.remove(&(j.end, id));
        // No asset is the target of two jobs: a target must be idle.
        if let Some(t) = j.target {
            self.targets.remove(&t);
        }
        holds(j).into_iter().for_each(|asset| self.release(asset));
    }

    pub fn trip_in(&mut self, id: u64, x: &Shipment) {
        let (Some(a), Some(b)) = (self.at(&x.from), self.at(&x.to)) else { return };
        self.here[a].outbound.insert(id);
        self.here[b].inbound.insert(id);
        self.arrivals.insert((x.arrives, id));
        *self.held.entry(x.vehicle).or_default() += 1;
    }

    pub fn trip_out(&mut self, id: u64, x: &Shipment) {
        let (Some(a), Some(b)) = (self.at(&x.from), self.at(&x.to)) else { return };
        self.here[a].outbound.remove(&id);
        self.here[b].inbound.remove(&id);
        self.arrivals.remove(&(x.arrives, id));
        self.release(x.vehicle);
    }

    fn release(&mut self, asset: u64) {
        if let Some(n) = self.held.get_mut(&asset) {
            *n -= 1;
            if *n == 0 {
                self.held.remove(&asset);
            }
        }
    }

    pub fn held(&self, asset: u64) -> i64 {
        self.held.get(&asset).copied().unwrap_or(0)
    }

    pub fn is_target(&self, asset: u64) -> bool {
        self.targets.contains(&asset)
    }

    pub fn assets(&self, site: &str) -> impl Iterator<Item = u64> + '_ {
        self.at(site).into_iter().flat_map(|i| &self.here[i].assets).copied()
    }

    pub fn jobs(&self, site: &str) -> impl Iterator<Item = u64> + '_ {
        self.at(site).into_iter().flat_map(|i| &self.here[i].jobs).copied()
    }

    pub fn inbound(&self, site: &str) -> impl Iterator<Item = u64> + '_ {
        self.at(site).into_iter().flat_map(|i| &self.here[i].inbound).copied()
    }

    /// Shipments a site sends or expects, by identity.
    pub fn trips(&self, site: &str) -> BTreeSet<u64> {
        let here = self.at(site).map(|i| &self.here[i]);
        here.into_iter().flat_map(|h| h.inbound.iter().chain(&h.outbound)).copied().collect()
    }

    /// Place in the specification of the first link from one site to another.
    pub fn road(&self, from: &str, to: &str) -> Option<usize> {
        self.plan.as_ref()?.road.get(&(self.at(from)?, self.at(to)?)).copied()
    }

    /// Links that begin or end at a site, in order of the specification.
    pub fn roads_at(&self, site: &str) -> &[usize] {
        self.at(site).map_or(&[], |i| &self.plan.as_ref().expect("live").roads_at[i])
    }

    pub fn first_end(&self) -> Option<i64> {
        self.ends.first().map(|(t, _)| *t)
    }

    pub fn first_arrival(&self) -> Option<i64> {
        self.arrivals.first().map(|(t, _)| *t)
    }

    pub fn ending(&self, tick: i64) -> Vec<u64> {
        self.ends.range((tick, 0)..=(tick, u64::MAX)).map(|(_, id)| *id).collect()
    }

    pub fn arriving(&self, tick: i64) -> Vec<u64> {
        self.arrivals.range((tick, 0)..=(tick, u64::MAX)).map(|(_, id)| *id).collect()
    }

    pub fn conditioned(&mut self) -> &mut BTreeSet<String> {
        &mut self.conditioned
    }

    pub fn with_conditions(&self) -> impl Iterator<Item = &String> {
        self.conditioned.iter()
    }

    pub fn periods(&self) -> impl Iterator<Item = i64> + '_ {
        self.plan.iter().flat_map(|p| &p.periods).copied()
    }

    /// Sites with a budget that is renewed.
    pub fn metered(&self) -> Vec<String> {
        self.plan.as_ref().map_or(vec![], |p| p.metered.clone())
    }

    /// Supply of the site with this place in name order, if still known.
    pub fn supply(&mut self, place: usize) -> &mut Option<(i64, i64)> {
        &mut self.supply[place]
    }

    pub fn assets_by_place(&self, place: usize) -> &BTreeSet<u64> {
        &self.here[place].assets
    }
}

/// Assets a job holds, each once.
fn holds(j: &Job) -> BTreeSet<u64> {
    j.tools.iter().copied().chain(j.target).collect()
}

/// Whether an asset feeds its site.
pub fn works(a: &Asset) -> bool {
    a.status == AssetStatus::Available
}
