// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seeded generator of production goals for Gate 5. It writes problems, never
//! answers: whether a goal is reachable is unknown here and is decided by the
//! independent oracle (`audit/iccr3/reference/oracle.py`).

use crate::kernel::sha;
use crate::spec::*;
use crate::worlds::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// "Have `qty` of `resource` in stock at `site` no later than `deadline`."
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub site: String,
    pub resource: String,
    pub qty: i64,
    pub deadline: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Problem {
    pub id: String,
    /// What the generator took away; a bias, not a promise.
    pub family: String,
    pub goal: Goal,
    /// Documented standard process: the recipes a shop would look up.
    pub library: BTreeSet<String>,
    pub spec: WorldSpec,
}

pub const FAMILIES: [&str; 12] = [
    "documented",
    "undocumented-step",
    "material-substitution",
    "component-substitution",
    "machine-substitution",
    "sequence",
    "topology",
    "recycling",
    "energy-substitution",
    "bottleneck",
    "missing-capability",
    "design",
];

fn amounts<const N: usize>(items: [(&str, i64); N]) -> Amounts {
    items.into_iter().map(|(r, n)| (r.to_string(), n)).collect()
}

/// All pieces weigh a kilogram, so a mass balance is a count.
fn job(r: &mut Rng, effect: Effect, inputs: Amounts, outputs: Amounts, capability: &str, energy: i64) -> RecipeSpec {
    let count = |a: &Amounts| a.values().sum::<i64>();
    RecipeSpec {
        effect,
        min_grade: 0,
        extracts: Amounts::new(),
        exports: false,
        waste_g: (count(&inputs) - count(&outputs)) * 1000,
        inputs,
        outputs,
        uses: vec![Use { capability: capability.into(), min_precision: 0, wear: 1, sets_grade: false }],
        energy,
        releases: 0,
        duration: r.range(2, 7),
        yield_ppm: PPM,
        grade_delta: 0,
        max_grade: 1000,
        occupies: Amounts::new(),
    }
}

const CRAFTS: [&str; 5] = ["cut", "form", "join", "coat", "heat"];

/// Documented steps from metal to product.
const LAST_STEPS: [&str; 4] = ["blank-first", "blank-then-part", "frame-of-metal-a", "assemble-part"];

fn standard_time(recipes: &BTreeMap<String, RecipeSpec>) -> i64 {
    LAST_STEPS.iter().map(|s| recipes[*s].duration).sum()
}

pub fn problem(seed: u64) -> Problem {
    let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407));
    let r = &mut rng;
    let family = FAMILIES[(seed % FAMILIES.len() as u64) as usize];
    let craft = |r: &mut Rng| *r.pick(&CRAFTS);
    let mut recipes: BTreeMap<String, RecipeSpec> = BTreeMap::new();
    let mut library = BTreeSet::new();

    // Two ores, two metals, fuel and scrap below; blanks, parts, a finish and
    // the product above. Every number and every assignment of crafts is drawn.
    let names = [
        "ore-a",
        "ore-b",
        "fuel",
        "scrap",
        "metal-a",
        "metal-b",
        "blank",
        "rough",
        "part",
        "cast-part",
        "frame",
        "product",
    ];
    let resources = names.map(|n| (n.to_string(), ResourceSpec { unit: "kg".into(), mass_g: 1000, energy: 0 })).into();
    for (ore, metal) in [("ore-a", "metal-a"), ("ore-b", "metal-b")] {
        let (n, out) = (r.range(3, 5), r.range(2, 3));
        let energy = r.range(60, 120);
        let smelt = job(r, Effect::Transform, amounts([(ore, n)]), amounts([(metal, out)]), "heat", energy);
        recipes.insert(format!("smelt-{ore}"), smelt);
        let mut mine = job(r, Effect::Transform, Amounts::new(), amounts([(ore, 4)]), "mine", 15);
        (mine.extracts, mine.waste_g) = (amounts([(ore, 4)]), 0);
        recipes.insert(format!("mine-{ore}"), mine);
        // Fuel replaces most of the electricity.
        let with_fuel = amounts([(ore, n), ("fuel", 1)]);
        let burn = job(r, Effect::Transform, with_fuel, amounts([(metal, out)]), "heat", energy / 6);
        recipes.insert(format!("burn-{ore}"), burn);
    }
    let remelt = job(r, Effect::Transform, amounts([("scrap", 3)]), amounts([("metal-a", 2)]), "heat", 50);
    recipes.insert("remelt".into(), remelt);
    // The same two operations in either order, through different intermediates.
    let (first, second) = (craft(r), craft(r));
    let (e1, e2) = (r.range(10, 40), r.range(10, 40));
    let step = |r: &mut Rng, from, to, craft: &str, e| {
        job(r, Effect::Transform, amounts([(from, 2)]), amounts([(to, 2)]), craft, e)
    };
    recipes.insert("blank-first".into(), step(r, "metal-a", "blank", first, e1));
    recipes.insert("blank-then-part".into(), step(r, "blank", "part", second, e2));
    recipes.insert("rough-first".into(), step(r, "metal-a", "rough", second, e2));
    recipes.insert("rough-then-part".into(), step(r, "rough", "part", first, e1));
    let e = r.range(40, 90);
    let c = craft(r);
    recipes
        .insert("cast".into(), job(r, Effect::Transform, amounts([("metal-b", 3)]), amounts([("cast-part", 2)]), c, e));
    for metal in ["metal-a", "metal-b"] {
        let (c, e) = (craft(r), r.range(15, 50));
        let made = job(r, Effect::Transform, amounts([(metal, 3)]), amounts([("frame", 2), ("scrap", 1)]), c, e);
        recipes.insert(format!("frame-of-{metal}"), made);
    }
    for part in ["part", "cast-part"] {
        let (c, e) = (craft(r), r.range(15, 50));
        let (p, f) = (r.range(1, 2), r.range(1, 2));
        let made = job(r, Effect::Transform, amounts([(part, p), ("frame", f)]), amounts([("product", 1)]), c, e);
        recipes.insert(format!("assemble-{part}"), made);
    }
    let standard = ["mine-ore-a", "smelt-ore-a", "blank-first", "blank-then-part", "frame-of-metal-a", "assemble-part"];
    library.extend(standard.map(String::from));

    // One machine kind per craft, some with a second; each buildable.
    let mut kinds: BTreeMap<String, KindSpec> = BTreeMap::new();
    for c in CRAFTS.iter().chain(&["mine", "carry", "power"]) {
        let mass = r.range(3, 5);
        let mut capabilities = BTreeSet::from([c.to_string()]);
        if CRAFTS.contains(c) && r.range(0, 3) == 0 {
            capabilities.insert(craft(r).to_string());
        }
        let axis = |r: &mut Rng, effect, gain| AxisSpec {
            effect,
            max_level: r.range(2, 3),
            gain_pct: gain,
            added_inputs: amounts([("metal-a", 1)]),
            added_energy: r.range(2, 10),
        };
        let mut axes = BTreeMap::new();
        if CRAFTS.contains(c) {
            let (speed, thrift) = (r.range(30, 60), r.range(15, 28));
            axes.insert("speed".to_string(), axis(r, AxisEffect::Speed, speed));
            axes.insert("thrift".to_string(), axis(r, AxisEffect::Energy, thrift));
        }
        let kind = KindSpec {
            mass_g: mass * 1000,
            space: 1,
            slots: 1,
            life: r.range(40, 90),
            fatigue: 5,
            ageing: 0,
            capabilities,
            generates: if *c == "power" { r.range(4, 8) } else { 0 },
            stores: 0,
            haul_g: if *c == "carry" { 2_000 } else { 0 },
            axes,
            provides: Amounts::new(),
        };
        kinds.insert(c.to_string(), kind);
        let k = || c.to_string();
        let mut build = job(r, Effect::Build { kind: k() }, amounts([("metal-a", mass)]), Amounts::new(), "join", 30);
        build.waste_g = 0;
        recipes.insert(format!("build-{c}"), build);
        for (verb, effect) in [
            ("commission", Effect::Commission { kind: k() }),
            ("validate", Effect::Validate { kind: k() }),
            ("research", Effect::Research { kind: k() }),
        ] {
            let mut easy = job(r, effect, Amounts::new(), Amounts::new(), "cut", 8);
            (easy.uses, easy.duration) = (vec![], r.range(1, 4));
            recipes.insert(format!("{verb}-{c}"), easy);
        }
    }

    let everything: BTreeSet<String> = recipes.keys().cloned().collect();
    let mut qty = r.range(1, 3);
    let has = |k: &str| SeedAsset { kind: k.into(), precision: 800 };
    let stocked = |r: &mut Rng| ["metal-a", "blank", "part", "frame"].map(|n| (n.to_string(), r.range(0, 1))).into();
    let mut home = SiteSpec {
        space: 14,
        energy: r.range(900, 1_600),
        energy_store: 3_000,
        energy_inflow: 12,
        reserves: ["ore-a", "ore-b"]
            .map(|o| (o.to_string(), ReserveSpec { amount: 60, capacity: 60, regen: 0 }))
            .into(),
        inventory: stocked(r),
        inventory_grade: 800,
        assets: CRAFTS.iter().chain(&["mine", "power"]).map(|k| has(k)).collect(),
        authorized: everything.clone(),
        infrastructure: Amounts::new(),
        budgets: BTreeMap::new(),
    };
    let mut deadline = r.range(90, 160);
    let mut sites = BTreeMap::new();
    let mut links = vec![];
    let mut goal_site = "home";
    let forbid = |s: &mut SiteSpec, prefix: &str| s.authorized.retain(|x| !x.starts_with(prefix));
    let scarce = r.range(0, 4) == 0;
    match family {
        "documented" => {}
        "undocumented-step" => {
            let lost = *r.pick(&standard[1..]);
            forbid(&mut home, lost);
        }
        "material-substitution" => {
            home.reserves.get_mut("ore-a").expect("declared").amount = r.range(0, 6);
            home.inventory.insert("scrap".into(), 0);
        }
        "component-substitution" => {
            forbid(&mut home, if r.range(0, 1) == 0 { "assemble-part" } else { "blank-" });
        }
        "machine-substitution" => {
            // The machine some documented step relies on.
            let step = *r.pick(&LAST_STEPS);
            let gone = recipes[step].uses[0].capability.clone();
            home.assets.retain(|a| !kinds[&a.kind].capabilities.contains(&gone));
            forbid(&mut home, "build-");
        }
        "sequence" => {
            let step = *r.pick(&["blank-first", "blank-then-part"]);
            forbid(&mut home, step);
        }
        "topology" => {
            // Neither place has every craft; goods must travel.
            let away_crafts: BTreeSet<&str> = (0..2).map(|_| craft(r)).collect();
            let mut away = home.clone();
            home.assets.retain(|a| !away_crafts.contains(a.kind.as_str()));
            away.assets.retain(|a| away_crafts.contains(a.kind.as_str()));
            away.reserves.clear();
            for s in [&mut home, &mut away] {
                forbid(s, "build-");
                s.assets.extend([has("carry"), has("carry")]);
            }
            away.assets.push(has("power"));
            sites.insert("away".to_string(), away);
            for (from, to) in [("home", "away"), ("away", "home")] {
                let delay = r.range(2, 6);
                links.push(LinkSpec { from: from.into(), to: to.into(), delay, energy_per_kg: r.range(1, 5) });
            }
            goal_site = *r.pick(&["home", "away"]);
            deadline += 60;
        }
        "recycling" => {
            home.reserves.clear();
            home.inventory.insert("scrap".into(), r.range(12, 30));
        }
        "energy-substitution" => {
            home.energy = r.range(120, 420);
            home.energy_inflow = 1;
            home.inventory.insert("fuel".into(), r.range(2, 6));
        }
        "bottleneck" => {
            // Enough metal for a series, too little time for one machine each.
            qty = r.range(4, 8);
            home.inventory.insert("metal-a".into(), qty * r.range(5, 9));
            deadline = qty * standard_time(&recipes) * r.range(25, 60) / 100;
        }
        "missing-capability" => {
            let gone = *r.pick(&["cut", "form", "coat"]);
            home.assets.retain(|a| a.kind != gone);
            home.inventory.insert("metal-a".into(), r.range(0, 6));
        }
        _ => {
            // Too little energy or time for the machines as they are.
            qty = r.range(5, 10);
            home.inventory.insert("metal-a".into(), qty * r.range(6, 9));
            if r.range(0, 2) > 0 {
                let usual: i64 = LAST_STEPS.iter().map(|s| recipes[*s].energy).sum();
                (home.energy, home.energy_inflow) = (qty * usual * r.range(45, 85) / 100, 0);
                deadline += 100;
            } else {
                deadline = qty * standard_time(&recipes) * r.range(25, 60) / 100;
            }
        }
    }
    if scarce && family != "documented" {
        // Resource shortages of every sort; many of these goals are hopeless.
        match r.range(0, 3) {
            0 => {
                home.reserves.clear();
                home.inventory.values_mut().for_each(|n| *n = (*n).min(2));
            }
            1 => (home.energy, home.energy_inflow) = (r.range(10, 80), 0),
            2 => deadline = r.range(5, 14),
            _ => forbid(&mut home, "assemble-"),
        }
    }
    sites.insert("home".to_string(), home);
    let truth = |r: &mut Rng| [("speed", *r.pick(&[100, 100, 60, 0])), ("thrift", *r.pick(&[100, 100, 60, 0]))];
    let mut truth_pct = BTreeMap::new();
    for c in CRAFTS {
        truth_pct.extend(truth(r).map(|(a, t)| (format!("{c}/{a}"), t)));
    }
    let spec = WorldSpec {
        schema: SCHEMA.into(),
        name: "goal".into(),
        epoch: 1_000,
        resources,
        kinds,
        recipes,
        sites,
        links,
        hidden: Hidden { disturbances: vec![], truth_pct },
    };
    let id = format!("{seed}-{}", &sha(family.as_bytes())[..4]);
    let goal = Goal { site: goal_site.into(), resource: "product".into(), qty, deadline };
    Problem { id, family: family.into(), goal, library, spec }
}
