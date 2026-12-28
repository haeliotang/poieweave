// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reference world: a machine shop that mines, smelts, machines, assembles,
//! measures, repairs, recycles and can rebuild every machine it consists of.

use crate::planner::Policy;
use crate::spec::*;
use std::collections::{BTreeMap, BTreeSet};

fn amounts(items: &[(&str, i64)]) -> Amounts {
    items.iter().map(|(r, n)| (r.to_string(), *n)).collect()
}

fn tool(capability: &str, min_precision: i64, wear: i64, sets_grade: bool) -> Use {
    Use { capability: capability.into(), min_precision, wear, sets_grade }
}

fn recipe(
    effect: Effect,
    inputs: &[(&str, i64)],
    outputs: &[(&str, i64)],
    uses: Vec<Use>,
    energy: i64,
    duration: i64,
) -> RecipeSpec {
    RecipeSpec {
        effect,
        inputs: amounts(inputs),
        min_grade: 0,
        extracts: Amounts::new(),
        outputs: amounts(outputs),
        exports: false,
        waste_g: 0,
        uses,
        energy,
        releases: 0,
        duration,
        yield_ppm: PPM,
        grade_delta: 0,
        max_grade: 1000,
        occupies: Amounts::new(),
    }
}

/// Knobs that distinguish sustaining, degrading and improving shops.
#[derive(Clone, Copy, Debug)]
pub struct Shop {
    pub ore: i64,
    pub ore_regen: i64,
    /// Precision gained or lost each time a machine builds a machine.
    pub copy_delta: i64,
}

impl Default for Shop {
    fn default() -> Self {
        Shop { ore: 4_000, ore_regen: 1, copy_delta: 0 }
    }
}

/// kind, capability, parts, modules, steel, life, generates
const MACHINES: [(&str, &str, i64, i64, i64, i64, i64); 6] = [
    ("miner", "mine", 4, 1, 4, 60, 0),
    ("furnace", "heat", 3, 1, 8, 60, 0),
    ("lathe", "turn", 6, 3, 4, 90, 0),
    ("assembler", "assemble", 5, 2, 3, 90, 0),
    ("gauge", "measure", 1, 2, 1, 60, 0),
    ("solar", "power", 3, 1, 3, 90, 12),
];

pub fn machine_shop(shop: Shop) -> WorldSpec {
    let gram = |m| ResourceSpec { unit: "piece".into(), mass_g: m, energy: 0 };
    let resources: BTreeMap<String, ResourceSpec> = [
        ("ore", 1000),
        ("steel", 1000),
        ("scrap", 1000),
        ("part", 1000),
        ("module", 2000),
        ("goods", 1000),
        ("optic", 1000),
    ]
    .map(|(r, m)| (r.to_string(), gram(m)))
    .into();
    let mut kinds = BTreeMap::new();
    let mut recipes = BTreeMap::new();

    let mut mine = recipe(Effect::Transform, &[], &[("ore", 8)], vec![tool("mine", 0, 1, false)], 40, 4);
    mine.extracts = amounts(&[("ore", 8)]);
    recipes.insert("mine".to_string(), mine);
    let mut smelt = recipe(Effect::Transform, &[("ore", 8)], &[("steel", 6)], vec![tool("heat", 0, 1, false)], 110, 5);
    (smelt.waste_g, smelt.grade_delta) = (2000, 1000);
    recipes.insert("smelt".into(), smelt);
    let mut recycle =
        recipe(Effect::Transform, &[("scrap", 4)], &[("steel", 3)], vec![tool("heat", 0, 1, false)], 50, 4);
    (recycle.waste_g, recycle.grade_delta) = (1000, 1000);
    recipes.insert("recycle".into(), recycle);
    let turn = recipe(
        Effect::Transform,
        &[("steel", 5)],
        &[("part", 4), ("scrap", 1)],
        vec![tool("turn", 300, 1, true)],
        30,
        4,
    );
    recipes.insert("turn-part".into(), turn);
    let uses = vec![tool("turn", 600, 1, true), tool("measure", 500, 1, false)];
    recipes.insert(
        "turn-module".into(),
        recipe(Effect::Transform, &[("part", 2), ("steel", 1)], &[("module", 1), ("scrap", 1)], uses, 40, 5),
    );
    let mut serve = recipe(
        Effect::Transform,
        &[("part", 2), ("steel", 2)],
        &[("goods", 4)],
        vec![tool("assemble", 0, 1, false)],
        30,
        4,
    );
    serve.exports = true;
    recipes.insert("serve".into(), serve);
    // A demanding service only a more precise lathe than any seed can offer.
    let mut fine =
        recipe(Effect::Transform, &[("module", 1)], &[("optic", 2)], vec![tool("turn", 900, 1, true)], 30, 4);
    fine.exports = true;
    recipes.insert("serve-fine".into(), fine);

    for (kind, capability, parts, modules, steel, life, generates) in MACHINES {
        let mass = parts + 2 * modules + steel;
        let spec = KindSpec {
            mass_g: mass * 1000,
            space: 1,
            slots: 1,
            life,
            fatigue: life / 6,
            ageing: 1,
            capabilities: BTreeSet::from([capability.to_string()]),
            generates,
            stores: 0,
            haul_g: 0,
            axes: BTreeMap::new(),
            provides: Amounts::new(),
        };
        kinds.insert(kind.to_string(), spec);
        let k = || kind.to_string();
        let uses = vec![tool("turn", 400, 1, true), tool("assemble", 0, 2, false)];
        let mut build = recipe(
            Effect::Build { kind: k() },
            &[("part", parts), ("module", modules), ("steel", steel)],
            &[],
            uses,
            60,
            8,
        );
        build.grade_delta = shop.copy_delta;
        recipes.insert(format!("build-{kind}"), build);
        let uses = vec![tool("measure", 0, 1, false)];
        recipes.insert(format!("commission-{kind}"), recipe(Effect::Commission { kind: k() }, &[], &[], uses, 10, 2));
        let effect = Effect::Repair { kind: k(), restore: life };
        let uses = vec![tool("assemble", 0, 1, false)];
        recipes.insert(format!("repair-{kind}"), recipe(effect, &[("part", 2)], &[("scrap", 2)], uses, 20, 3));
        // The assembler has to be repairable and scrappable by its twin.
        let uses = vec![tool("assemble", 0, 1, false)];
        let mut scrap = recipe(Effect::Scrap { kind: k() }, &[], &[("scrap", mass * 4 / 5)], uses, 15, 3);
        scrap.waste_g = (mass - mass * 4 / 5) * 1000;
        recipes.insert(format!("scrap-{kind}"), scrap);
    }
    let fleet = [("miner", 1), ("furnace", 1), ("lathe", 2), ("assembler", 2), ("gauge", 1), ("solar", 3)];
    let assets =
        fleet.iter().flat_map(|(k, n)| (0..*n).map(|_| SeedAsset { kind: k.to_string(), precision: 850 })).collect();
    let site = SiteSpec {
        space: 24,
        energy: 2_000,
        energy_store: 6_000,
        energy_inflow: 80,
        reserves: [(
            "ore".to_string(),
            ReserveSpec { amount: shop.ore, capacity: shop.ore.max(1), regen: shop.ore_regen },
        )]
        .into(),
        inventory: amounts(&[("steel", 20), ("part", 10), ("module", 2)]),
        inventory_grade: 850,
        assets,
        authorized: recipes.keys().cloned().collect(),
        infrastructure: Amounts::new(),
        budgets: BTreeMap::new(),
    };
    WorldSpec {
        schema: SCHEMA.into(),
        name: "machine-shop".into(),
        epoch: 100,
        resources,
        kinds,
        recipes,
        sites: [("shop".to_string(), site)].into(),
        links: vec![],
        hidden: Hidden::default(),
    }
}

pub fn shop_policy() -> Policy {
    Policy {
        site: "shop".into(),
        fleet: amounts(&[("miner", 1), ("furnace", 1), ("lathe", 2), ("assembler", 2), ("gauge", 1), ("solar", 3)]),
        service: "serve".into(),
        batches_per_cycle: 1,
        cycle: 50,
        since: 0,
        buffers: amounts(&[("steel", 12), ("part", 10), ("module", 2)]),
        repair_pct: 40,
        renew_pct: 60,
        protect_kit: false,
        parallel: false,
        exact_commissioning: false,
        hold_back: false,
        standard: BTreeMap::new(),
        project: None,
        poll: 10,
        market: None,
    }
}

/// The reference shop with a declared design space, dearer machine time than
/// demand allows, and design gains that only an experiment can reveal.
/// `crowded` shops have ore to spare but little floor space; the others can add
/// machines freely until the ore runs short.
pub fn evolving_shop(seed: u64, crowded: bool) -> WorldSpec {
    let mut spec = machine_shop(Shop { ore: 12_000, ore_regen: if crowded { 8 } else { 2 }, copy_delta: 0 });
    let mut r = Rng(seed ^ 0xE701);
    spec.name = "evolving-shop".into();
    let site = spec.sites.get_mut("shop").expect("shop");
    site.space = if crowded { 22 } else { 40 };
    site.energy_inflow = 160;
    for (kind, k) in &mut spec.kinds {
        let axis = |effect, gain_pct| AxisSpec {
            effect,
            max_level: 3,
            gain_pct,
            added_inputs: amounts(&[("part", 1)]),
            added_energy: 20,
        };
        k.axes.insert("life".into(), axis(AxisEffect::Life, 25));
        if kind == "solar" {
            k.axes.insert("output".into(), axis(AxisEffect::Generation, 20));
        } else {
            k.axes.insert("speed".into(), axis(AxisEffect::Speed, 20));
            k.axes.insert("thrift".into(), axis(AxisEffect::Energy, 12));
        }
        for axis in k.axes.keys() {
            // A third of the promises are empty or harmful.
            let truth = *r.pick(&[-40, 0, 40, 70, 100, 120]);
            spec.hidden.truth_pct.insert(format!("{kind}/{axis}"), truth);
        }
        let uses = vec![tool("turn", 0, 2, false), tool("measure", 0, 1, false)];
        let effect = Effect::Research { kind: kind.clone() };
        let mut research = recipe(effect, &[("steel", 4), ("module", 1)], &[("scrap", 4)], uses, 150, 20);
        research.waste_g = 2_000;
        let uses = vec![tool("measure", 0, 2, false)];
        let validate = recipe(Effect::Validate { kind: kind.clone() }, &[], &[], uses, 60, 10);
        for (verb, recipe) in [("research", research), ("validate", validate)] {
            let id = format!("{verb}-{kind}");
            site.authorized.insert(id.clone());
            spec.recipes.insert(id, recipe);
        }
    }
    spec
}

pub const STRATEGIES: [&str; 3] = ["lean", "kit", "kit-and-spares"];

/// Maintenance strategies compared under identical disturbances.
pub fn strategy(name: &str) -> Policy {
    let mut p = shop_policy();
    p.protect_kit = name != "lean";
    if name == "kit-and-spares" {
        for kind in ["miner", "furnace", "gauge"] {
            p.fleet.insert(kind.into(), 2);
        }
    }
    p
}

/// SplitMix64: the frozen generator for every seeded choice in ICCR-III.
pub struct Rng(pub u64);

impl Rng {
    pub fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `lo..=hi`.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.draw() % (hi - lo + 1) as u64) as i64
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.range(0, items.len() as i64 - 1) as usize]
    }
}

/// Machine kinds of the reference shop.
pub fn machine_kinds() -> Vec<&'static str> {
    MACHINES.iter().map(|m| m.0).collect()
}

/// Production stages a site may know, with their recipes; an empty list stands
/// for building and commissioning machines.
pub const STAGES: [(&str, &[&str]); 4] = [
    ("metal", &["mine", "smelt", "recycle"]),
    ("parts", &["turn-part", "turn-module"]),
    ("machines", &[]),
    ("goods", &["make-goods"]),
];

const GENERALIST: [(&str, i64); 7] =
    [("miner", 2), ("furnace", 2), ("lathe", 2), ("assembler", 3), ("gauge", 2), ("solar", 3), ("truck", 2)];

/// Machines per stage; each row has as many as a generalist.
const SPECIALIST: [&[(&str, i64)]; 4] = [
    &[("miner", 4), ("furnace", 5), ("assembler", 2), ("solar", 3), ("truck", 2)],
    &[("lathe", 6), ("gauge", 2), ("assembler", 2), ("solar", 3), ("truck", 3)],
    &[("lathe", 4), ("gauge", 2), ("assembler", 4), ("solar", 3), ("truck", 3)],
    &[("assembler", 10), ("solar", 3), ("truck", 3)],
];

pub fn federation_kinds() -> Vec<String> {
    machine_kinds().into_iter().chain(["truck"]).map(String::from).collect()
}

/// `n` sites on a ring with roads up to four places away. Every organisation
/// gets the same endowments, initial machines per site, stocks and roads:
///
/// - `autarky`: every site knows everything, and there are no roads;
/// - `open`: the same generalists with roads;
/// - `specialist`: every site knows one stage (two when `n` is 2), so that
///   from eight sites on each stage exists at several places;
/// - `isolated`: the specialists without roads;
/// - `concentrated`: as `specialist`, but only one site knows how to build
///   machines, with twice the machines and floor space, while the others that
///   would are mere consumers.
pub fn federation(n: usize, organisation: &str, endowment: &str, seed: u64) -> (WorldSpec, Vec<Policy>) {
    let mut spec = machine_shop(Shop { ore: 600, ore_regen: 4, copy_delta: 0 });
    let mut r = Rng(seed ^ 0xFEDE);
    spec.name = format!("{organisation}-{n}-{endowment}");
    let resource = |mass_g, energy| ResourceSpec { unit: "piece".into(), mass_g, energy };
    spec.resources.insert("cell-empty".into(), resource(1000, 0));
    spec.resources.insert("cell-full".into(), resource(1000, 100));

    let mass = 10_000;
    let mut truck = KindSpec { mass_g: mass, life: 60, fatigue: 10, haul_g: 40_000, ..spec.kinds["solar"].clone() };
    (truck.capabilities, truck.generates) = (BTreeSet::from(["haul".to_string()]), 0);
    spec.kinds.insert("truck".into(), truck);
    let solar = spec.kinds.get_mut("solar").expect("solar");
    (solar.generates, solar.life, solar.fatigue) = (40, 60, 10);
    // Idle machines age out as well within the horizon of an experiment.
    spec.epoch = 50;
    for verb in ["build", "commission", "repair", "scrap"] {
        let mut copy = spec.recipes[&format!("{verb}-solar")].clone();
        let kind = "truck".to_string();
        copy.effect = match copy.effect {
            Effect::Build { .. } => Effect::Build { kind },
            Effect::Commission { .. } => Effect::Commission { kind },
            Effect::Repair { .. } => Effect::Repair { kind, restore: 60 },
            _ => Effect::Scrap { kind },
        };
        match verb {
            "build" => copy.inputs = amounts(&[("part", 4), ("module", 1), ("steel", 4)]),
            "scrap" => (copy.outputs, copy.waste_g) = (amounts(&[("scrap", 8)]), 2_000),
            _ => {}
        }
        spec.recipes.insert(format!("{verb}-truck"), copy);
    }
    let mut make = spec.recipes.remove("serve").expect("serve");
    make.exports = false;
    spec.recipes.insert("make-goods".into(), make);
    spec.recipes.remove("serve-fine");
    let mut consume = recipe(Effect::Transform, &[("goods", 20)], &[("goods", 20)], vec![], 0, 1);
    consume.exports = true;
    spec.recipes.insert("consume".into(), consume);
    spec.recipes.insert(
        "charge".into(),
        recipe(Effect::Transform, &[("cell-empty", 20)], &[("cell-full", 20)], vec![], 2_200, 5),
    );
    let mut discharge = recipe(Effect::Transform, &[("cell-full", 20)], &[("cell-empty", 20)], vec![], 0, 2);
    discharge.releases = 1_900;
    spec.recipes.insert("discharge".into(), discharge);

    // Ore and sunlight, dealt out within every group of four sites.
    let mut ore = vec![];
    let mut sun = vec![];
    while ore.len() < n {
        let (mut a, mut b) = if endowment == "even" { ([4; 4], [100; 4]) } else { ([12, 3, 1, 0], [160, 120, 90, 30]) };
        for deck in [&mut a, &mut b] {
            for i in (1..4).rev() {
                deck.swap(i, r.range(0, i as i64) as usize);
            }
        }
        ore.extend(a);
        sun.extend(b);
    }
    let plain = spec.sites.remove("shop").expect("shop");
    let planned = !matches!(organisation, "autarky" | "open");
    let mut policies = vec![];
    // Within a group the richest deposit gets the metal stage.
    let stage_of = |i: usize| -> usize {
        let base = i / 4 * 4;
        let group = &ore[base..base + 4];
        let rich = (0..4).max_by_key(|k| (group[*k], 4 - k)).expect("four sites");
        (i % 4 + 4 - rich) % 4
    };
    let first_builder = (0..n).find(|i| n > 2 && stage_of(*i) == 2);
    for i in 0..n {
        let mut knows: Vec<usize> = match (planned, n) {
            (false, _) => (0..4).collect(),
            (true, 2) => {
                let metal = ore[0] < ore[1];
                if (i == 1) == metal {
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
                    &[("miner", 3), ("furnace", 3), ("assembler", 5), ("solar", 3), ("truck", 2)]
                } else {
                    &[("lathe", 5), ("gauge", 2), ("assembler", 4), ("solar", 3), ("truck", 2)]
                };
                fleet = amounts(joint);
            }
            _ => fleet.extend(amounts(SPECIALIST[knows[0]])),
        }
        let mut space = 24;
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
            let stage = |k: &usize| match STAGES[*k].1 {
                [] => id.starts_with("build-") || id.starts_with("commission-"),
                recipes => recipes.contains(&id.as_str()),
            };
            let common = ["consume", "charge", "discharge"].contains(&id.as_str());
            common || id.starts_with("repair-") || id.starts_with("scrap-") || knows.iter().any(stage)
        };
        site.authorized = spec.recipes.keys().filter(|id| known(id)).cloned().collect();
        site.space = space;
        site.energy_inflow = sun[i];
        site.reserves.get_mut("ore").expect("ore").regen = ore[i];
        site.reserves.get_mut("ore").expect("ore").capacity = 1_200;
        site.inventory = amounts(&[("steel", 24), ("part", 20), ("module", 3), ("goods", 20), ("cell-empty", 40)]);
        let precision = 850;
        site.assets =
            fleet.iter().flat_map(|(kind, n)| (0..*n).map(|_| SeedAsset { kind: kind.clone(), precision })).collect();
        let id = format!("s{i:02}");
        // Inputs for a few batches per machine; more when they come by road.
        let depth = if planned { 5 } else { 2 };
        let mut buffers = amounts(&[("part", 8), ("goods", 40)]);
        for id in &site.authorized {
            let r = &spec.recipes[id];
            let machines = |u: &Use| {
                let able = |(k, n): (&String, &i64)| spec.kinds[k].capabilities.contains(&u.capability).then_some(*n);
                fleet.iter().filter_map(able).sum::<i64>()
            };
            let lines = r.uses.iter().map(machines).min().unwrap_or(0);
            for (res, n) in &r.inputs {
                let stage = matches!(r.effect, Effect::Transform) && !r.exports;
                if stage && !["cell-empty", "cell-full"].contains(&res.as_str()) {
                    *buffers.entry(res.clone()).or_default() += depth * n * lines;
                }
            }
        }
        policies.push(Policy {
            site: id.clone(),
            fleet,
            service: "consume".into(),
            batches_per_cycle: 60,
            cycle: 50,
            since: 0,
            buffers,
            repair_pct: 40,
            renew_pct: 60,
            protect_kit: true,
            parallel: true,
            exact_commissioning: false,
            hold_back: false,
            standard: BTreeMap::new(),
            project: None,
            poll: 10,
            market: None,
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
