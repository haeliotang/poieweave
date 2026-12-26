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
        duration,
        yield_ppm: PPM,
        grade_delta: 0,
        max_grade: 1000,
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
    let gram = |m| ResourceSpec { unit: "piece".into(), mass_g: m };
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
        standard: BTreeMap::new(),
        project: None,
        poll: 10,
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
