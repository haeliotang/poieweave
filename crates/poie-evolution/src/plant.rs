// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A second world: a process plant. It differs from the machine shop in how
//! it is built, not only in its numbers:
//!
//! * no energy arrives from outside. The plant pumps crude, distils it and
//!   burns part of the fuel; an empty store cannot be refilled;
//! * distilling yields fuel and pitch together, in fixed proportion, at a loss;
//! * few, large units, some of which run two batches at once;
//! * a new machine is as precise as the plate it is made of, so quality is
//!   inherited through the rolling mill, not through the machine that builds;
//! * commissioning is a pressure test by a boiler, which also serves customers.

use crate::evolve::Setting;
use crate::experiments::{generations_in, metabolism_in, Generations, Lineage, Row, CLASSES};
use crate::federation::Realm;
use crate::planner::Policy;
use crate::spec::*;
use crate::worlds::Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const SITE: &str = "plant";
const FOREVER: i64 = 1 << 40;
const ALL: i64 = 1_000;

/// kind, capability, plate, brick, life, slots, space
const UNITS: [(&str, &str, i64, i64, i64, i64, i64); 6] = [
    ("rig", "extract", 5, 0, 120, 2, 2),
    ("still", "distil", 6, 2, 160, 2, 3),
    ("boiler", "fire", 4, 3, 120, 1, 2),
    ("furnace", "smelt", 3, 6, 120, 2, 3),
    ("mill", "roll", 6, 1, 180, 1, 2),
    ("welder", "weld", 3, 0, 180, 1, 1),
];
const FLEET: [(&str, i64); 6] = [("rig", 1), ("still", 1), ("boiler", 3), ("furnace", 1), ("mill", 1), ("welder", 2)];

pub fn unit_kinds() -> Vec<&'static str> {
    UNITS.iter().map(|u| u.0).collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Plant {
    pub crude: i64,
    pub ore: i64,
    pub regen: i64,
    /// Precision gained or lost each time a machine is built.
    pub copy_delta: i64,
    /// The crude field does not seep back.
    pub dry: bool,
}

impl Default for Plant {
    fn default() -> Self {
        Plant { crude: 4_000, ore: 4_000, regen: 1, copy_delta: 0, dry: false }
    }
}

fn amounts(items: &[(&str, i64)]) -> Amounts {
    items.iter().map(|(r, n)| (r.to_string(), *n)).collect()
}

fn step(
    effect: Effect,
    inputs: &[(&str, i64)],
    outputs: &[(&str, i64)],
    tool: &str,
    energy: i64,
    duration: i64,
) -> RecipeSpec {
    let (inputs, outputs) = (amounts(inputs), amounts(outputs));
    let pieces = |a: &Amounts| a.values().sum::<i64>();
    RecipeSpec {
        effect,
        min_grade: 0,
        extracts: Amounts::new(),
        exports: false,
        // Every piece weighs a kilogram; what is not accounted for is loss.
        waste_g: (pieces(&inputs) - pieces(&outputs)).max(0) * 1000,
        inputs,
        outputs,
        uses: vec![Use { capability: tool.into(), min_precision: 0, wear: 1, sets_grade: false }],
        energy,
        releases: 0,
        duration,
        yield_ppm: PPM,
        grade_delta: 0,
        max_grade: 1000,
        occupies: Amounts::new(),
    }
}

pub fn process_plant(plant: Plant) -> WorldSpec {
    let piece = |energy| ResourceSpec { unit: "kg".into(), mass_g: 1000, energy };
    let names = ["crude", "fuel", "pitch", "ore", "metal", "slag", "plate", "offcut", "brick", "heat", "foil"];
    let mut resources: BTreeMap<String, ResourceSpec> = names.map(|n| (n.to_string(), piece(0))).into();
    resources.insert("crude".into(), piece(30));
    resources.insert("fuel".into(), piece(50));

    let mut recipes = BTreeMap::new();
    for (name, what, n) in [("pump", "crude", 6), ("dig", "ore", 8)] {
        let mut r = step(Effect::Transform, &[], &[(what, n)], "extract", 10, 3);
        (r.extracts, r.waste_g) = (amounts(&[(what, n)]), 0);
        recipes.insert(name.to_string(), r);
    }
    let mut distil = step(Effect::Transform, &[("crude", 6)], &[("fuel", 4), ("pitch", 1)], "distil", 30, 5);
    distil.yield_ppm = 950_000;
    recipes.insert("distil".into(), distil);
    let mut burn = step(Effect::Transform, &[("fuel", 2)], &[], "fire", 0, 2);
    burn.releases = 90;
    recipes.insert("burn".into(), burn);
    let fresh = |mut r: RecipeSpec| {
        r.grade_delta = 1000;
        r
    };
    recipes.insert(
        "reduce".into(),
        fresh(step(Effect::Transform, &[("ore", 4), ("pitch", 1)], &[("metal", 3), ("slag", 2)], "smelt", 90, 5)),
    );
    recipes.insert("remelt".into(), fresh(step(Effect::Transform, &[("offcut", 4)], &[("metal", 3)], "smelt", 40, 4)));
    recipes.insert(
        "fire-brick".into(),
        fresh(step(Effect::Transform, &[("slag", 3), ("pitch", 1)], &[("brick", 3)], "smelt", 40, 4)),
    );
    let mut roll = step(Effect::Transform, &[("metal", 5)], &[("plate", 4), ("offcut", 1)], "roll", 30, 4);
    (roll.uses[0].min_precision, roll.uses[0].sets_grade) = (500, true);
    recipes.insert("roll".into(), roll);
    let mut serve = step(Effect::Transform, &[("fuel", 2), ("plate", 1)], &[("heat", 3)], "fire", 10, 4);
    serve.exports = true;
    recipes.insert("serve".into(), serve);
    // Thin plate that no seed mill is precise enough to roll.
    let mut fine = step(Effect::Transform, &[("plate", 2)], &[("foil", 2)], "roll", 30, 4);
    (fine.uses[0].min_precision, fine.uses[0].sets_grade, fine.exports) = (900, true, true);
    recipes.insert("serve-fine".into(), fine);

    let mut kinds = BTreeMap::new();
    for (kind, capability, plate, brick, life, slots, space) in UNITS {
        let spec = KindSpec {
            mass_g: (plate + brick) * 1000,
            space,
            slots,
            life,
            fatigue: life / 6,
            ageing: 1,
            capabilities: BTreeSet::from([capability.to_string()]),
            generates: 0,
            stores: 0,
            haul_g: 0,
            axes: BTreeMap::new(),
            provides: Amounts::new(),
        };
        kinds.insert(kind.to_string(), spec);
        let k = || kind.to_string();
        let mut build = step(Effect::Build { kind: k() }, &[("plate", plate), ("brick", brick)], &[], "weld", 60, 8);
        (build.waste_g, build.uses[0].wear, build.grade_delta) = (0, 2, plant.copy_delta);
        build.inputs.retain(|_, n| *n > 0);
        recipes.insert(format!("build-{kind}"), build);
        recipes.insert(format!("commission-{kind}"), step(Effect::Commission { kind: k() }, &[], &[], "fire", 10, 2));
        let mend = Effect::Repair { kind: k(), restore: life };
        recipes.insert(format!("repair-{kind}"), step(mend, &[("plate", 2)], &[("offcut", 2)], "weld", 20, 3));
        let kept = (plate + brick) * 4 / 5;
        let mut scrap = step(Effect::Scrap { kind: k() }, &[], &[("offcut", kept)], "weld", 15, 3);
        scrap.waste_g = (plate + brick - kept) * 1000;
        recipes.insert(format!("scrap-{kind}"), scrap);
    }
    let assets =
        FLEET.iter().flat_map(|(k, n)| (0..*n).map(|_| SeedAsset { kind: k.to_string(), precision: 850 })).collect();
    let reserve = |amount: i64| ReserveSpec { amount, capacity: amount.max(1), regen: plant.regen };
    let field = ReserveSpec { regen: if plant.dry { 0 } else { plant.regen }, ..reserve(plant.crude) };
    let site = SiteSpec {
        space: 40,
        energy: 2_000,
        energy_store: 4_000,
        energy_inflow: 0,
        reserves: [("crude".to_string(), field), ("ore".to_string(), reserve(plant.ore))].into(),
        inventory: amounts(&[("fuel", 20), ("pitch", 4), ("metal", 10), ("plate", 14), ("brick", 8)]),
        inventory_grade: 850,
        assets,
        authorized: recipes.keys().cloned().collect(),
        infrastructure: Amounts::new(),
        budgets: BTreeMap::new(),
    };
    WorldSpec {
        schema: SCHEMA.into(),
        name: "process-plant".into(),
        epoch: 100,
        resources,
        kinds,
        recipes,
        sites: [(SITE.to_string(), site)].into(),
        links: vec![],
        hidden: Hidden::default(),
    }
}

pub fn plant_policy() -> Policy {
    Policy {
        site: SITE.into(),
        fleet: amounts(&FLEET),
        service: "serve".into(),
        batches_per_cycle: 1,
        cycle: 50,
        since: 0,
        buffers: amounts(&[("fuel", 16), ("metal", 10), ("plate", 14), ("brick", 6)]),
        repair_pct: 40,
        renew_pct: 60,
        protect_kit: false,
        parallel: false,
        exact_commissioning: true,
        hold_back: false,
        standard: BTreeMap::new(),
        project: None,
        poll: 10,
        market: None,
    }
}

/// The three maintenance strategies of the machine shop, carried over, and
/// one of this world's own: `fuel-reserve` is `lean` with a deep fuel stock.
pub fn plant_strategy(name: &str) -> Policy {
    let mut p = plant_policy();
    p.protect_kit = name.starts_with("kit");
    if name == "fuel-reserve" {
        p.buffers.insert("fuel".into(), 60);
    }
    if name == "kit-and-spares" {
        for kind in ["rig", "still", "furnace", "mill"] {
            p.fleet.insert(kind.into(), 2);
        }
    }
    p
}

fn at(tick: i64, what: Disturbance) -> Scheduled {
    Scheduled { tick, site: SITE.into(), what }
}

const STOCKS: [&str; 7] = ["fuel", "pitch", "metal", "slag", "plate", "offcut", "brick"];

/// Mild mixed background: one disturbance roughly every 40 cycles. A drought
/// cannot touch a plant that receives no energy, so there is none.
pub fn background(seed: u64, ticks: i64) -> Vec<Scheduled> {
    let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) ^ 0x9_1A47);
    let kinds = unit_kinds();
    let (mut tick, mut plan) = (0, vec![]);
    loop {
        tick += rng.range(500, 3_500);
        if tick >= ticks {
            return plan;
        }
        let kind = rng.pick(&kinds).to_string();
        let resource = rng.pick(&STOCKS).to_string();
        let ground = rng.pick(&["crude", "ore"]).to_string();
        let (ppm, duration) = (rng.range(100_000, 500_000), rng.range(200, 1_000));
        let what = match rng.range(0, 6) {
            0 => Disturbance::AssetFailure { kind, count: 1 },
            1 => Disturbance::AssetDestruction { kind, count: 1, max_generation: None },
            2 => Disturbance::StockLoss { resource, ppm },
            3 => Disturbance::ReserveLoss { resource: ground, ppm: ppm / 5 },
            4 => Disturbance::YieldDrop { ppm, duration },
            5 => Disturbance::WearSurge { ppm: ppm * 2, duration },
            _ => Disturbance::RegenDrop { ppm, duration },
        };
        plan.push(at(tick, what));
    }
}

/// One shock of a class with seeded time and size: `severe` is total and
/// permanent; otherwise it is heavy but partial or temporary.
pub fn shock(class: &str, severe: bool, seed: u64) -> WorldSpec {
    let mut rng = Rng(seed.wrapping_mul(0x9FB2_1C65_1E98_DF25) ^ 0x9_1A47);
    let mut plant = Plant::default();
    let tick = rng.range(1_500, 3_500);
    let (ppm, duration) = (rng.range(700_000, PPM), rng.range(1_500, 3_500));
    let hit = |rng: &mut Rng, total: &str| -> Vec<(String, i64)> {
        if severe {
            vec![(total.to_string(), ALL)]
        } else {
            // Everything of one kind, and one of several.
            vec![(rng.pick(&["rig", "still", "furnace", "mill"]).to_string(), ALL), (total.to_string(), 1)]
        }
    };
    let ground = |ppm: i64| ["crude", "ore"].map(|r| Disturbance::ReserveLoss { resource: r.into(), ppm });
    let what: Vec<Disturbance> = match class {
        // Without a welder nothing can be repaired or built again.
        "asset_failure" => {
            hit(&mut rng, "welder").into_iter().map(|(kind, count)| Disturbance::AssetFailure { kind, count }).collect()
        }
        // Without a boiler nothing can be commissioned, served or burnt.
        "asset_destruction" => hit(&mut rng, "boiler")
            .into_iter()
            .map(|(kind, count)| Disturbance::AssetDestruction { kind, count, max_generation: None })
            .collect(),
        "stock_loss" => {
            if severe {
                (plant.crude, plant.ore, plant.regen) = (300, 300, 0);
            }
            let loss = if severe { PPM } else { ppm };
            let mut v: Vec<Disturbance> =
                STOCKS.iter().map(|r| Disturbance::StockLoss { resource: r.to_string(), ppm: loss }).collect();
            if severe {
                v.extend(ground(PPM));
            }
            v
        }
        "reserve_loss" => {
            if severe {
                plant.regen = 0;
            }
            ground(if severe { PPM } else { ppm }).into()
        }
        // No energy arrives from outside: a control that must change nothing.
        "energy_drought" if severe => vec![Disturbance::EnergyDrought { ppm: PPM, duration: FOREVER }],
        "energy_drought" => vec![Disturbance::EnergyDrought { ppm, duration }],
        "yield_drop" if severe => vec![Disturbance::YieldDrop { ppm: PPM, duration: FOREVER }],
        "yield_drop" => vec![Disturbance::YieldDrop { ppm: ppm / 2, duration: duration / 3 }],
        "wear_surge" if severe => vec![Disturbance::WearSurge { ppm: 200 * PPM, duration: FOREVER }],
        "wear_surge" => vec![Disturbance::WearSurge { ppm: ppm * 2, duration: duration / 2 }],
        "regen_drop" => {
            (plant.crude, plant.ore) = (200, 200);
            let (ppm, duration) = if severe { (PPM, FOREVER) } else { (ppm, duration) };
            vec![Disturbance::RegenDrop { ppm, duration }]
        }
        // The plant's own energy supply: the fuel it holds and the field it
        // pumps. Total: the field is gone and does not seep back.
        "fuel_cut" => {
            plant.dry = severe;
            let loss = if severe { PPM } else { ppm };
            ["fuel", "crude"]
                .map(|r| Disturbance::StockLoss { resource: r.into(), ppm: loss })
                .into_iter()
                .chain([Disturbance::ReserveLoss { resource: "crude".into(), ppm: loss }])
                .collect()
        }
        other => panic!("unknown disturbance class {other}"),
    };
    let mut spec = process_plant(plant);
    spec.hidden.disturbances = what.into_iter().map(|w| at(tick, w)).collect();
    spec
}

/// The plant with a design space, for the technology tournament: every unit
/// can be made to last longer, work faster or use less energy. What a design
/// really gains is hidden and drawn per seed. `crowded` plants have rich
/// ground and little floor; the others the reverse.
pub fn evolving_plant(seed: u64, crowded: bool) -> WorldSpec {
    let regen = if crowded { 8 } else { 2 };
    let mut spec = process_plant(Plant { crude: 12_000, ore: 12_000, regen, ..Plant::default() });
    let mut r = Rng(seed ^ 0xE701);
    spec.name = "evolving-plant".into();
    let site = spec.sites.get_mut(SITE).expect("the plant");
    site.space = if crowded { 40 } else { 60 };
    for (kind, k) in &mut spec.kinds {
        let axis = |effect, gain_pct| AxisSpec {
            effect,
            max_level: 3,
            gain_pct,
            added_inputs: amounts(&[("plate", 1)]),
            added_energy: 20,
        };
        k.axes.insert("life".into(), axis(AxisEffect::Life, 25));
        k.axes.insert("speed".into(), axis(AxisEffect::Speed, 20));
        // The energy a still draws ends up in the fuel: it cannot be saved.
        if kind != "still" {
            k.axes.insert("thrift".into(), axis(AxisEffect::Energy, 12));
        }
        for axis in k.axes.keys() {
            // A third of the promises are empty or harmful.
            let truth = *r.pick(&[-40, 0, 40, 70, 100, 120]);
            spec.hidden.truth_pct.insert(format!("{kind}/{axis}"), truth);
        }
        // A design is drawn up in plate and brick and proven under pressure.
        let study = Effect::Research { kind: kind.clone() };
        let mut research = step(study, &[("plate", 4), ("brick", 1)], &[("offcut", 4)], "weld", RESEARCH_ENERGY, 20);
        research.uses[0].wear = 2;
        let mut validate = step(Effect::Validate { kind: kind.clone() }, &[], &[], "fire", 60, 10);
        validate.uses[0].wear = 2;
        for (verb, recipe) in [("research", research), ("validate", validate)] {
            let id = format!("{verb}-{kind}");
            site.authorized.insert(id.clone());
            spec.recipes.insert(id, recipe);
        }
    }
    spec
}

pub const RESEARCH_ENERGY: i64 = 150;

fn plant_demand() -> Policy {
    let mut policy = plant_strategy("kit-and-spares");
    // More demand than any strategy can meet, and stocks to work ahead.
    (policy.batches_per_cycle, policy.parallel, policy.hold_back) = (30, true, true);
    policy.buffers = amounts(&[("crude", 24), ("fuel", 40), ("ore", 16), ("metal", 20), ("plate", 24), ("brick", 8)]);
    policy
}

/// The technology tournament of the machine shop, held in the plant. With no
/// sun to add, a plant short of energy adds a still.
pub const EVOLVING: Setting = Setting { world: evolving_plant, policy: plant_demand, background, power: "still" };

pub fn metabolism(strategy: &str, seeds: &[u64], horizon: i64, shock_cycles: i64, out: Option<&Path>) -> Vec<Row> {
    let calm = |seed: u64| {
        let mut spec = process_plant(Plant::default());
        spec.hidden.disturbances = background(seed, horizon * plant_policy().cycle);
        spec
    };
    let classes: Vec<&str> = CLASSES.into_iter().chain(["fuel_cut"]).collect();
    metabolism_in(&plant_strategy(strategy), &classes, &calm, &shock, seeds, horizon, shock_cycles, out)
}

pub fn generations(depth: i64, cycles: i64, out: Option<&Path>) -> Generations {
    let base = Plant::default();
    let plant = Lineage {
        make: &|copy_delta, finite| {
            let (crude, ore, regen) = if finite { (100, 100, 0) } else { (base.crude, base.ore, base.regen) };
            process_plant(Plant { crude, ore, regen, copy_delta, dry: false })
        },
        policy: plant_policy(),
        unbuildable: "build-mill",
        makers: vec!["welder"],
        kinds: unit_kinds(),
        improving_cycles: 1_400,
    };
    generations_in(&plant, depth, cycles, out)
}

/// Production stages of the plant; the empty list is machine building.
pub const PLANT_STAGES: [(&str, &[&str]); 4] = [
    ("fuel", &["pump", "distil"]),
    ("metal", &["dig", "reduce", "remelt", "fire-brick", "roll"]),
    ("machines", &[]),
    ("heat", &["make-heat"]),
];

const GENERALIST: [(&str, i64); 7] =
    [("rig", 2), ("still", 2), ("boiler", 4), ("furnace", 2), ("mill", 2), ("welder", 2), ("truck", 2)];

/// Machines per stage; each row has as many as a generalist. Every site needs
/// a boiler to burn fuel and a welder to mend what it has.
const SPECIALIST: [&[(&str, i64)]; 4] = [
    &[("rig", 4), ("still", 4), ("boiler", 3), ("welder", 2), ("truck", 3)],
    &[("rig", 3), ("furnace", 4), ("mill", 3), ("boiler", 2), ("welder", 2), ("truck", 2)],
    &[("welder", 7), ("boiler", 6), ("truck", 3)],
    &[("boiler", 10), ("welder", 2), ("truck", 4)],
];

pub fn federation_kinds() -> Vec<String> {
    unit_kinds().into_iter().chain(["truck"]).map(String::from).collect()
}

/// The federations of Round 48, of plants: `n` sites on a ring with roads up
/// to four places away, and the same five organisations. What differs is what
/// the plant differs in. No site has sunlight: energy is fuel, so a site
/// without crude lives on what others send, and the tradable form of energy
/// is the fuel itself rather than a cell charged at a loss.
pub fn plant_federation(n: usize, organisation: &str, endowment: &str, seed: u64) -> (WorldSpec, Vec<Policy>) {
    let mut spec = process_plant(Plant { crude: 600, ore: 600, regen: 4, ..Plant::default() });
    let mut r = Rng(seed ^ 0xFEDE);
    spec.name = format!("plants-{organisation}-{n}-{endowment}");
    // Idle machines age out as well within the horizon of an experiment.
    spec.epoch = 50;
    let truck = KindSpec {
        mass_g: 4_000,
        space: 1,
        slots: 1,
        life: 60,
        fatigue: 10,
        haul_g: 40_000,
        capabilities: BTreeSet::from(["haul".to_string()]),
        ..spec.kinds["welder"].clone()
    };
    spec.kinds.insert("truck".into(), truck);
    for verb in ["build", "commission", "repair", "scrap"] {
        let mut copy = spec.recipes[&format!("{verb}-welder")].clone();
        let kind = "truck".to_string();
        copy.effect = match copy.effect {
            Effect::Build { .. } => Effect::Build { kind },
            Effect::Commission { .. } => Effect::Commission { kind },
            Effect::Repair { .. } => Effect::Repair { kind, restore: 60 },
            _ => Effect::Scrap { kind },
        };
        match verb {
            "build" => copy.inputs = amounts(&[("plate", 4)]),
            "scrap" => (copy.outputs, copy.waste_g) = (amounts(&[("offcut", 3)]), 1_000),
            _ => {}
        }
        spec.recipes.insert(format!("{verb}-truck"), copy);
    }
    let mut make = spec.recipes.remove("serve").expect("serve");
    make.exports = false;
    spec.recipes.insert("make-heat".into(), make);
    spec.recipes.remove("serve-fine");
    let mut consume = step(Effect::Transform, &[("heat", 6)], &[("heat", 6)], "fire", 0, 1);
    (consume.exports, consume.uses) = (true, vec![]);
    spec.recipes.insert("consume".into(), consume);

    // Crude and ore, dealt out within every group of four sites.
    let (mut crude, mut ore) = (vec![], vec![]);
    while crude.len() < n {
        let (mut a, mut b) = if endowment == "even" { ([4; 4], [4; 4]) } else { ([12, 3, 1, 0], [12, 3, 1, 0]) };
        for deck in [&mut a, &mut b] {
            for i in (1..4).rev() {
                deck.swap(i, r.range(0, i as i64) as usize);
            }
        }
        crude.extend(a);
        ore.extend(b);
    }
    let plain = spec.sites.remove(SITE).expect("the plant");
    let planned = !matches!(organisation, "autarky" | "open");
    let mut policies = vec![];
    // Two sites get the two richer shares of each, and complement each other:
    // with no sun to fall back on, the poorer half of a deal could not live.
    if n == 2 {
        for deck in [&mut crude, &mut ore] {
            deck.retain(|v| *v > 1);
        }
        if (crude[0] < crude[1]) == (ore[0] < ore[1]) {
            ore.swap(0, 1);
        }
    }
    // Within a group the richest field gets the fuel stage and, of the
    // others, the richest deposit the metal stage.
    let stage_of = |i: usize| -> usize {
        let base = i / 4 * 4;
        let best = |of: &[i64], skip: Option<usize>| {
            (0..4).filter(|k| Some(*k) != skip).max_by_key(|k| (of[base + k], 4 - k)).expect("four sites")
        };
        let fuel = best(&crude, None);
        let metal = best(&ore, Some(fuel));
        let rest: Vec<usize> = (0..4).filter(|k| *k != fuel && *k != metal).collect();
        match i - base {
            k if k == fuel => 0,
            k if k == metal => 1,
            k if k == rest[0] => 2,
            _ => 3,
        }
    };
    let first_builder = (0..n).find(|i| n > 2 && stage_of(*i) == 2);
    for i in 0..n {
        let mut knows: Vec<usize> = match (planned, n) {
            (false, _) => (0..4).collect(),
            (true, 2) => {
                if (i == 1) == (crude[0] < crude[1]) {
                    vec![0, 3]
                } else {
                    vec![1, 2]
                }
            }
            _ => vec![stage_of(i)],
        };
        let mut fleet = Amounts::new();
        match (planned, n) {
            (false, _) => fleet = amounts(&GENERALIST),
            (true, 2) => {
                let joint: &[(&str, i64)] = if knows[0] == 0 {
                    &[("rig", 3), ("still", 3), ("boiler", 6), ("welder", 2), ("truck", 2)]
                } else {
                    &[("rig", 2), ("furnace", 3), ("mill", 2), ("boiler", 3), ("welder", 4), ("truck", 2)]
                };
                fleet = amounts(joint);
            }
            _ => fleet.extend(amounts(SPECIALIST[knows[0]])),
        }
        let mut space = 44;
        if organisation == "concentrated" && knows == [2] {
            if Some(i) == first_builder {
                fleet.values_mut().for_each(|n| *n *= 2);
                space *= 2;
            } else {
                (fleet, knows) = (Amounts::new(), vec![]);
            }
        }
        let mut site = plain.clone();
        let known = |id: &String| {
            let stage = |k: &usize| match PLANT_STAGES[*k].1 {
                [] => id.starts_with("build-") || id.starts_with("commission-"),
                recipes => recipes.contains(&id.as_str()),
            };
            let common = ["consume", "burn"].contains(&id.as_str());
            common || id.starts_with("repair-") || id.starts_with("scrap-") || knows.iter().any(stage)
        };
        site.authorized = spec.recipes.keys().filter(|id| known(id)).cloned().collect();
        site.space = space;
        for (name, regen) in [("crude", crude[i]), ("ore", ore[i])] {
            let reserve = site.reserves.get_mut(name).expect("a reserve");
            (reserve.regen, reserve.capacity) = (regen, 1_200);
        }
        site.inventory =
            amounts(&[("fuel", 30), ("pitch", 4), ("metal", 10), ("plate", 24), ("brick", 10), ("heat", 30)]);
        let precision = 850;
        site.assets =
            fleet.iter().flat_map(|(kind, n)| (0..*n).map(|_| SeedAsset { kind: kind.clone(), precision })).collect();
        let id = format!("s{i:02}");
        // Inputs for a few batches per machine; more when they come by road.
        let depth = if planned { 5 } else { 2 };
        let mut buffers = amounts(&[("plate", 8), ("heat", 12)]);
        for id in &site.authorized {
            let r = &spec.recipes[id];
            let machines = |u: &Use| {
                let able = |(k, n): (&String, &i64)| spec.kinds[k].capabilities.contains(&u.capability).then_some(*n);
                fleet.iter().filter_map(able).sum::<i64>()
            };
            let lines = r.uses.iter().map(machines).min().unwrap_or(0);
            for (res, n) in &r.inputs {
                if matches!(r.effect, Effect::Transform) && !r.exports {
                    *buffers.entry(res.clone()).or_default() += depth * n * lines;
                }
            }
        }
        policies.push(Policy {
            site: id.clone(),
            fleet,
            service: "consume".into(),
            batches_per_cycle: 60,
            protect_kit: true,
            parallel: true,
            buffers,
            ..plant_policy()
        });
        spec.sites.insert(id, site);
    }
    if !matches!(organisation, "autarky" | "isolated") {
        for i in 0..n {
            for j in 0..n {
                let apart = (i as i64 - j as i64).rem_euclid(n as i64).min((j as i64 - i as i64).rem_euclid(n as i64));
                if (1..=4).contains(&apart) {
                    let (from, to) = (format!("s{i:02}"), format!("s{j:02}"));
                    spec.links.push(LinkSpec { from, to, delay: 4 + 2 * apart, energy_per_kg: 1 + apart });
                }
            }
        }
    }
    (spec, policies)
}

pub const PLANTS: Realm = Realm {
    world: plant_federation,
    background,
    stages: &PLANT_STAGES,
    kinds: federation_kinds,
    product: "heat",
    stocks: &["fuel", "metal", "plate", "brick", "heat"],
    carrier: "fuel",
};
