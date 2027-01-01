// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The ten mandatory Gate 1 invariants, evaluated on a complete state.

use crate::index::Index;
use crate::kernel::{AssetStatus, Lot, State, World};
use crate::spec::Effect;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Invariant {
    MaterialBalance,
    EnergyBalance,
    InventoryNonNegativity,
    CapacityAdmissibility,
    AssetIdentityUniqueness,
    CapabilityCausality,
    TemporalCausality,
    AuthorizationPreservation,
    NoDoubleCounting,
    NoUnaccountedExternalInput,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Violation {
    pub invariant: Invariant,
    pub detail: String,
}

pub fn audit(world: &World) -> Vec<Violation> {
    use Invariant::*;
    // Derived here from the state alone, not taken from the kernel.
    let mut state = world.state.clone();
    state.index = Index::of(&state, &world.spec);
    let (spec, s) = (&*world.spec, &state);
    let mut found = vec![];
    let mut check = |ok: bool, invariant: Invariant, detail: String| {
        if !ok {
            found.push(Violation { invariant, detail });
        }
    };

    let kept = &world.state.index;
    check(!kept.live() || kept.agrees(&s.index), CapacityAdmissibility, "the kernel's index is out of date".into());

    let m = &s.mass;
    let expected = m.initial_g + m.regenerated_g - m.exported_g - m.lost_g;
    let present = world.present_mass();
    check(present == expected, MaterialBalance, format!("{present} g present, {expected} g accounted"));

    for (name, site) in &s.sites {
        let e = &site.energy_ledger;
        let expected = e.initial + e.generated + e.released - e.used;
        check(site.energy == expected, EnergyBalance, format!("{name}: {} stored, {expected} accounted", site.energy));
        let negative = site.energy < 0
            || site.waste_g < 0
            || site.reserves.values().any(|n| *n < 0)
            || site.lots.values().flatten().any(|l| l.qty <= 0);
        check(!negative, InventoryNonNegativity, format!("{name}: non-positive holding"));
        let limits = &spec.sites[name];
        let used = s.space_used(spec, name);
        check(used <= limits.space, CapacityAdmissibility, format!("{name}: {used} of {} space", limits.space));
        let over = s.overloaded(spec, name);
        check(over.is_none(), CapacityAdmissibility, format!("{name}: more {over:?} held than exists"));
        for (meter, n) in &site.spent {
            let within = limits.budgets.get(meter).is_some_and(|b| (1..=b.limit).contains(n));
            check(within, AuthorizationPreservation, format!("{name}: {n} spent on {meter}"));
        }
        if limits.budgets.get("energy").is_some_and(|b| b.period == 0) {
            let metered = site.spent.get("energy").copied().unwrap_or(0);
            check(metered == e.used, AuthorizationPreservation, format!("{name}: {metered} of {} metered", e.used));
        }
        let most = limits.energy_inflow * s.tick;
        check(
            e.generated <= most && e.initial == limits.energy,
            NoUnaccountedExternalInput,
            format!("{name}: {} generated, at most {most} declared", e.generated),
        );
        for (r, n) in &site.regenerated {
            let most = limits.reserves.get(r).map_or(0, |v| v.regen * s.tick);
            check(*n <= most, NoUnaccountedExternalInput, format!("{name}: {n} {r} received, {most} declared"));
        }
    }
    let regenerated: i64 = s.sites.values().map(|x| spec.mass(&x.regenerated)).sum();
    let declared: i64 = spec
        .sites
        .values()
        .map(|x| {
            let reserves: i64 = x.reserves.iter().map(|(r, v)| v.amount * spec.resources[r].mass_g).sum();
            reserves + spec.mass(&x.inventory) + x.assets.iter().map(|a| spec.kinds[&a.kind].mass_g).sum::<i64>()
        })
        .sum();
    check(
        regenerated == m.regenerated_g && declared == m.initial_g,
        NoUnaccountedExternalInput,
        "boundary ledger disagrees with the declared world".into(),
    );

    // Carriers move energy between places and times but never add any.
    let lots = |m: &BTreeMap<String, Vec<Lot>>| -> i64 {
        m.iter().map(|(r, l)| spec.resources[r].energy * l.iter().map(|l| l.qty).sum::<i64>()).sum()
    };
    let held = |x: &crate::kernel::Site| x.energy + lots(&x.lots) + spec.stored(&x.reserves);
    let present = s.sites.values().map(held).sum::<i64>() + s.shipments.values().map(|x| lots(&x.lots)).sum::<i64>();
    let begun = |x: &crate::spec::SiteSpec| {
        let reserves: i64 = x.reserves.iter().map(|(r, v)| v.amount * spec.resources[r].energy).sum();
        x.energy + spec.stored(&x.inventory) + reserves
    };
    let received = |x: &crate::kernel::Site| x.energy_ledger.generated + spec.stored(&x.regenerated);
    let most = spec.sites.values().map(begun).sum::<i64>() + s.sites.values().map(received).sum::<i64>();
    check(present <= most, NoUnaccountedExternalInput, format!("{present} energy present, {most} ever received"));

    let mut ids = BTreeSet::new();
    let all_lots =
        s.sites.values().flat_map(|x| x.lots.values()).chain(s.shipments.values().flat_map(|x| x.lots.values()));
    for lot in all_lots.flatten() {
        check(ids.insert(lot.id) && lot.id <= s.next_id, NoDoubleCounting, format!("lot {} appears twice", lot.id));
        check(lot.origin < lot.id || lot.origin == 0, TemporalCausality, format!("lot {} predates its origin", lot.id));
    }
    let mut shipped = BTreeSet::new();
    for id in s.shipments.values().flat_map(|x| &x.assets) {
        let there = s.assets.get(id).is_some_and(|a| a.status == AssetStatus::InTransit && a.site.is_empty());
        check(shipped.insert(id) && there, NoDoubleCounting, format!("asset {id} is not uniquely in transit"));
    }
    for (id, a) in &s.assets {
        let known = spec.kinds.contains_key(&a.kind) && (s.sites.contains_key(&a.site) || shipped.contains(id));
        check(
            ids.insert(*id) && *id <= s.next_id && known,
            AssetIdentityUniqueness,
            format!("asset {id} has no unique identity"),
        );
        let slots = spec.kinds.get(&a.kind).map_or(0, |k| k.slots);
        check(s.load(*id) <= slots, CapacityAdmissibility, format!("asset {id} is over capacity"));
        let made = if a.made_by == 0 {
            a.generation == 0 && a.makers.is_empty()
        } else {
            a.generation > 0 && a.made_by < *id && a.makers.iter().all(|m| *m < a.made_by)
        };
        check(made, TemporalCausality, format!("asset {id} lacks a causal origin"));
        let healthy = (a.status != AssetStatus::Available || a.health > 0) && a.health <= a.max_health;
        check(healthy, CapabilityCausality, format!("asset {id} is available without health"));
    }
    for (id, j) in &s.jobs {
        check(ids.insert(*id), NoDoubleCounting, format!("job {id} reuses an identity"));
        check(j.start <= s.tick && j.end > s.tick, TemporalCausality, format!("job {id} is outside its interval"));
        let authorized = spec.sites[&j.site].authorized.contains(&j.recipe);
        check(authorized, AuthorizationPreservation, format!("job {id} runs unauthorized {}", j.recipe));
        let Some(r) = spec.recipes.get(&j.recipe) else { continue };
        let held: BTreeSet<_> = j.tools.iter().chain(j.target.iter()).collect();
        check(
            held.len() == j.tools.len() + j.target.iter().count(),
            NoDoubleCounting,
            format!("job {id} counts an asset twice"),
        );
        for (tool, u) in j.tools.iter().zip(&r.uses) {
            let able = s.assets.get(tool).is_some_and(|a| {
                a.status == AssetStatus::Available
                    && a.site == j.site
                    && a.precision >= u.min_precision
                    && spec.kinds[&a.kind].capabilities.contains(&u.capability)
            });
            check(able, CapabilityCausality, format!("job {id} depends on incapable asset {tool}"));
        }
    }
    for (id, o) in &s.orders {
        check(ids.insert(*id) && *id <= s.next_id, NoDoubleCounting, format!("order {id} reuses an identity"));
        check(o.placed <= s.tick, TemporalCausality, format!("order {id} was placed in the future"));
        let authorized = spec.sites[&o.site].authorized.contains(&o.recipe);
        check(authorized, AuthorizationPreservation, format!("order {id} asks for unauthorized {}", o.recipe));
    }
    for (id, d) in &s.designs {
        let researched = spec.sites.values().any(|x| {
            x.authorized.iter().any(|r| matches!(&spec.recipes[r].effect, Effect::Research { kind } if *kind == d.kind))
        });
        check(researched, AuthorizationPreservation, format!("design {id} was never authorized"));
    }
    found
}

/// Deliberate state corruption, one per invariant, used as negative controls.
/// A counterexample is `(spec, journal prefix, corruption)` and is replayable.
pub fn corrupt(state: &mut State, invariant: Invariant) -> bool {
    use Invariant::*;
    // A corrupt state is looked at as it is.
    state.index = Index::default();
    let State { next_id, tick, sites, assets, jobs, .. } = state;
    let (tick, fresh) = (*tick, *next_id);
    let Some(site) = sites.values_mut().next() else { return false };
    match invariant {
        MaterialBalance => site.waste_g += 1,
        EnergyBalance => site.energy += 1,
        InventoryNonNegativity => match site.lots.values_mut().flatten().next() {
            Some(lot) => lot.qty = -lot.qty,
            None => return false,
        },
        CapacityAdmissibility => {
            let Some(job) = jobs.values().find(|j| !j.tools.is_empty()).cloned() else { return false };
            for i in 1..=64 {
                jobs.insert(fresh + i, job.clone());
            }
        }
        AssetIdentityUniqueness => {
            let Some(a) = assets.values().next().cloned() else { return false };
            assets.insert(fresh + 1, a);
        }
        CapabilityCausality => {
            let Some(tool) = jobs.values().find_map(|j| j.tools.first().copied()) else { return false };
            assets.get_mut(&tool).expect("tool").status = AssetStatus::Failed;
        }
        TemporalCausality => match jobs.values_mut().next() {
            Some(j) => j.end = tick,
            None => return false,
        },
        AuthorizationPreservation => match jobs.values_mut().next() {
            Some(j) => j.recipe = "forbidden".into(),
            None => return false,
        },
        NoDoubleCounting => match site.lots.values_mut().next() {
            Some(lots) => {
                let twin = lots[0].clone();
                lots.push(twin);
            }
            None => return false,
        },
        NoUnaccountedExternalInput => {
            // Books balance, but the boundary never declared this energy.
            site.energy += 1_000_000_000;
            site.energy_ledger.generated += 1_000_000_000;
        }
    }
    true
}

pub const ALL: [Invariant; 10] = [
    Invariant::MaterialBalance,
    Invariant::EnergyBalance,
    Invariant::InventoryNonNegativity,
    Invariant::CapacityAdmissibility,
    Invariant::AssetIdentityUniqueness,
    Invariant::CapabilityCausality,
    Invariant::TemporalCausality,
    Invariant::AuthorizationPreservation,
    Invariant::NoDoubleCounting,
    Invariant::NoUnaccountedExternalInput,
];
