// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Industrial networks of many sites (Gate 11): raw materials, some twenty
//! processes, roads, trucks, machines that wear, and customers far from what
//! they want. Contract: `audit/iccr3/round57/DEFINITIONS.md`.

use crate::spec::*;
use crate::worlds::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const TOPOLOGIES: [&str; 10] =
    ["chain", "ring", "star", "tree", "grid", "random", "small-world", "scale-free", "layered", "clusters"];

/// Process, inputs, product, pieces per batch, capability, duration, energy.
type Process = (&'static str, &'static [(&'static str, i64)], &'static str, i64, &'static str, i64, i64);

/// In an order in which every input comes before its use.
const PROCESSES: [Process; 24] = [
    ("mine-iron", &[], "iron-ore", 8, "mine", 4, 20),
    ("mine-copper", &[], "copper-ore", 8, "mine", 4, 20),
    ("dig-sand", &[], "sand", 8, "mine", 3, 15),
    ("pump-crude", &[], "crude", 8, "mine", 3, 15),
    ("smelt-iron", &[("iron-ore", 8)], "iron", 6, "heat", 5, 60),
    ("smelt-copper", &[("copper-ore", 8)], "copper", 6, "heat", 5, 60),
    ("melt-glass", &[("sand", 6)], "glass", 5, "heat", 4, 50),
    ("crack", &[("crude", 6)], "polymer", 5, "react", 4, 30),
    ("make-steel", &[("iron", 6)], "steel", 5, "heat", 5, 60),
    ("roll-sheet", &[("iron", 4)], "sheet", 4, "form", 3, 20),
    ("draw-wire", &[("copper", 4)], "wire", 4, "form", 3, 20),
    ("cast-resin", &[("polymer", 4)], "resin", 4, "react", 3, 20),
    ("etch-chip", &[("copper", 1), ("glass", 2), ("resin", 1)], "chip", 2, "etch", 6, 50),
    ("cut-gear", &[("steel", 4)], "gear", 3, "cut", 4, 30),
    ("cast-gear", &[("iron", 5)], "gear", 3, "heat", 6, 60),
    ("mould-case", &[("polymer", 3)], "case", 2, "form", 3, 20),
    ("press-case", &[("sheet", 3)], "case", 2, "form", 3, 20),
    ("make-board", &[("chip", 2), ("resin", 1)], "board", 2, "assemble", 4, 20),
    ("make-motor", &[("steel", 2), ("wire", 3)], "motor", 2, "assemble", 5, 20),
    ("make-cable", &[("polymer", 1), ("wire", 2)], "cable", 3, "form", 3, 15),
    ("make-pump", &[("case", 1), ("gear", 1), ("motor", 1)], "pump", 1, "assemble", 5, 20),
    ("make-controller", &[("board", 1), ("cable", 1), ("case", 1)], "controller", 1, "assemble", 5, 20),
    ("make-robot", &[("controller", 1), ("gear", 2), ("motor", 2)], "robot", 1, "assemble", 8, 30),
    ("make-kit", &[("cable", 1), ("gear", 1)], "kit", 1, "assemble", 3, 15),
];
const RAW: [&str; 4] = ["iron-ore", "copper-ore", "sand", "crude"];
const PRODUCTS: [&str; 3] = ["pump", "controller", "robot"];
/// Machine kind and its capability.
const MACHINES: [(&str, &str); 7] = [
    ("miner", "mine"),
    ("furnace", "heat"),
    ("reactor", "react"),
    ("former", "form"),
    ("etcher", "etch"),
    ("cutter", "cut"),
    ("assembler", "assemble"),
];
pub const HAUL: i64 = 20;
pub const KITS: i64 = 2;
/// Pieces one customer orders at most.
const PIECES: i64 = 6;
const PIECE_G: i64 = 1000;

pub fn site_name(i: usize) -> String {
    format!("n{i:05}")
}

/// Product families: more of them, and more kinds of goods, in larger worlds.
pub fn families(nodes: usize) -> usize {
    (1..).find(|f| f * f * 256 >= nodes).expect("finite").max(1)
}

fn in_family(name: &str, family: usize) -> String {
    // Repair kits are the same everywhere.
    if family == 0 || name == "kit" {
        name.into()
    } else {
        format!("{name}.{family}")
    }
}

/// Roads as pairs of sites; one pair stands for both directions.
pub fn topology(kind: &str, n: usize, rng: &mut Rng) -> Result<BTreeSet<(usize, usize)>, String> {
    let mut roads = BTreeSet::new();
    let mut add = |a: usize, b: usize| {
        if a != b {
            roads.insert((a.min(b), a.max(b)));
        }
    };
    let any = |rng: &mut Rng, below: usize| rng.range(0, below as i64 - 1) as usize;
    match kind {
        "chain" | "ring" | "small-world" => {
            (1..n).for_each(|i| add(i - 1, i));
            if kind != "chain" {
                add(n - 1, 0);
            }
            if kind == "small-world" {
                (0..n).for_each(|i| add(i, (i + 2) % n));
                (0..n / 4).for_each(|_| add(any(rng, n), any(rng, n)));
            }
        }
        "star" => (1..n).for_each(|i| add(0, i)),
        "tree" => (1..n).for_each(|i| add((i - 1) / 3, i)),
        "grid" => {
            let wide = (1..).find(|w| w * w >= n).expect("finite");
            for i in 0..n {
                if i % wide > 0 {
                    add(i - 1, i);
                }
                if i >= wide {
                    add(i - wide, i);
                }
            }
        }
        "random" => {
            (1..n).for_each(|i| add(any(rng, i), i));
            (0..n).for_each(|_| add(any(rng, n), any(rng, n)));
        }
        "scale-free" => {
            // New sites join by two roads, to sites in proportion to their roads.
            let mut ends = vec![0, 1];
            add(0, 1);
            for i in 2..n {
                for _ in 0..2 {
                    let to = *rng.pick(&ends);
                    add(i, to);
                    ends.extend([i, to]);
                }
            }
        }
        "layered" => {
            let layers = (1..).find(|k| 1 << k >= n).expect("finite").max(4);
            let wide = n.div_ceil(layers);
            for i in wide..n {
                let above = (i / wide - 1) * wide;
                add(above + i % wide, i);
                (0..2).for_each(|_| add(above + any(rng, wide), i));
            }
            // The first layer is a region, not a set of strangers.
            (1..wide.min(n)).for_each(|i| add(i - 1, i));
        }
        "clusters" => {
            for i in 0..n {
                let gate = i / 16 * 16;
                if i == gate {
                    if i > 0 {
                        add(any(rng, i / 16) * 16, i);
                        add(i - 16, i);
                    }
                } else {
                    add(gate, i);
                    add(gate + any(rng, i - gate), i);
                }
            }
        }
        other => return Err(format!("unknown topology: {other}")),
    }
    Ok(roads)
}

/// Goods somebody waits for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demand {
    pub site: usize,
    pub resource: String,
    pub pieces: i64,
}

pub struct Network {
    pub spec: WorldSpec,
    pub topology: String,
    pub demands: Vec<Demand>,
}

/// What customers ask for in one campaign: one site in four, a few
/// pieces of one product.
pub fn demands(spec: &WorldSpec, seed: u64) -> Vec<Demand> {
    let n = spec.sites.len();
    let mut rng = Rng(seed.wrapping_mul(0x9E6D_62D0_6F6A_9A9B) ^ 0xDE3A);
    let mut out = vec![];
    for (site, s) in spec.sites.values().enumerate() {
        let wants: Vec<&str> = s.authorized.iter().filter_map(|r| r.strip_prefix("use-")).collect();
        if !wants.is_empty() && (rng.range(1, 4) == 1 || n <= 16) {
            let resource = rng.pick(&wants).to_string();
            out.push(Demand { site, resource, pieces: rng.range(1, PIECES) });
        }
    }
    out
}

pub fn network(kind: &str, nodes: usize, seed: u64) -> Result<Network, String> {
    if nodes < 16 {
        return Err("a network has at least 16 sites".into());
    }
    let mut rng = Rng(seed ^ (nodes as u64) << 20);
    let amounts = |items: &[(String, i64)]| -> Amounts { items.iter().cloned().collect() };
    let families = families(nodes);
    let (mut resources, mut recipes) = (BTreeMap::new(), BTreeMap::new());
    let step = |effect, inputs: Amounts, capability: Option<&str>, duration, energy| RecipeSpec {
        effect,
        inputs,
        min_grade: 0,
        extracts: Amounts::new(),
        outputs: Amounts::new(),
        exports: false,
        waste_g: 0,
        uses: capability
            .map(|c| Use { capability: c.into(), min_precision: 0, wear: 1, sets_grade: false })
            .into_iter()
            .collect(),
        energy,
        releases: 0,
        duration,
        yield_ppm: PPM,
        grade_delta: 0,
        max_grade: 1000,
        occupies: Amounts::new(),
    };
    let mut processes: Vec<(String, &str)> = vec![];
    for f in 0..families {
        for (name, inputs, product, pieces, capability, duration, energy) in PROCESSES {
            if product == "kit" && f > 0 {
                continue;
            }
            // Robots take the next family's controllers: families are no islands.
            let of =
                |r: &str| in_family(r, if name == "make-robot" && r == "controller" { (f + 1) % families } else { f });
            let inputs: Vec<(String, i64)> = inputs.iter().map(|(r, n)| (of(r), *n)).collect();
            let used: i64 = inputs.iter().map(|(_, n)| n).sum();
            let mut r = step(Effect::Transform, amounts(&inputs), Some(capability), duration, energy);
            r.outputs = amounts(&[(in_family(product, f), pieces)]);
            if RAW.contains(&product) {
                r.extracts = r.outputs.clone();
            } else {
                r.waste_g = (used - pieces) * PIECE_G;
            }
            resources.insert(in_family(product, f), ResourceSpec { unit: "piece".into(), mass_g: PIECE_G, energy: 0 });
            recipes.insert(in_family(name, f), r);
            processes.push((in_family(name, f), capability));
        }
        for product in PRODUCTS {
            let mut r = step(Effect::Transform, amounts(&[(in_family(product, f), 1)]), None, 1, 1);
            (r.outputs, r.exports) = (r.inputs.clone(), true);
            recipes.insert(format!("use-{}", in_family(product, f)), r);
        }
    }
    let kind_of = |mass_g, life, capability: &str| KindSpec {
        mass_g,
        space: 1,
        slots: 1,
        life,
        fatigue: life / 10,
        ageing: 1,
        capabilities: [capability.to_string()].into(),
        generates: 0,
        stores: 0,
        haul_g: 0,
        axes: BTreeMap::new(),
        provides: Amounts::new(),
    };
    let mut kinds: BTreeMap<String, KindSpec> = BTreeMap::new();
    for (name, capability) in MACHINES {
        kinds.insert(name.into(), kind_of(500_000, 120, capability));
    }
    kinds.insert("solar".into(), KindSpec { generates: 1_000_000, ..kind_of(200_000, 3_000, "power") });
    kinds.insert("truck".into(), KindSpec { haul_g: HAUL * PIECE_G, ..kind_of(800_000, 1_000, "haul") });
    for name in kinds.keys() {
        let effect = Effect::Repair { kind: name.clone(), restore: kinds[name].life };
        let mut r = step(effect, amounts(&[("kit".into(), 1)]), None, 4, 10);
        r.waste_g = PIECE_G;
        recipes.insert(format!("repair-{name}"), r);
    }

    // Every process is known at some site before any is known twice as often
    // as another.
    let mut places: Vec<usize> = (0..3 * nodes).map(|i| i % nodes).collect();
    for i in (1..places.len()).rev() {
        places.swap(i, rng.range(0, i as i64) as usize);
    }
    let mut knows: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); nodes];
    for (i, site) in places.into_iter().enumerate() {
        knows[site].insert(i % processes.len());
    }
    let roads = topology(kind, nodes, &mut rng)?;
    let mut links = vec![];
    let mut out = vec![0i64; nodes];
    // A few customers can send but not receive; nobody depends on passing
    // through them.
    let stranded = |i: usize| match kind {
        "chain" | "ring" => i % 64 == 63 && i == nodes - 1,
        "tree" => i % 64 == 63 && 3 * i + 1 >= nodes,
        _ => i % 64 == 63,
    };
    for (a, b) in &roads {
        let (delay, one_way) = (rng.range(1, 4), rng.range(1, 20) == 1);
        let irregular = matches!(kind, "random" | "scale-free" | "small-world");
        for (from, to, there) in [(*a, *b, true), (*b, *a, !(irregular && one_way))] {
            if there && !stranded(to) {
                links.push(LinkSpec { from: site_name(from), to: site_name(to), delay, energy_per_kg: 1 });
                out[from] += 1;
            }
        }
    }
    let mut sites = BTreeMap::new();
    for (i, known) in knows.iter().enumerate() {
        let here: BTreeSet<&str> = known.iter().map(|p| processes[*p].1).collect();
        let mut assets: Vec<&str> = MACHINES.iter().filter(|(_, c)| here.contains(c)).map(|(k, _)| *k).collect();
        assets.push("solar");
        assets.extend((0..(out[i] + 1) / 2).map(|_| "truck"));
        let mut authorized: BTreeSet<String> = known.iter().map(|p| processes[*p].0.clone()).collect();
        authorized.extend(assets.iter().map(|k| format!("repair-{k}")));
        let raw = known.iter().flat_map(|p| recipes[&processes[*p].0].extracts.keys());
        let reserves = raw.map(|r| (r.clone(), ReserveSpec { amount: 80, capacity: 80, regen: 2 })).collect();
        if stranded(i) || rng.range(1, 2) == 1 {
            let product: &str = rng.pick::<&str>(&PRODUCTS);
            authorized.insert(format!("use-{}", in_family(product, rng.range(0, families as i64 - 1) as usize)));
        }
        let inflow = 40 + 10 * out[i];
        let site = SiteSpec {
            space: assets.len() as i64 + 4,
            energy: 4 * inflow,
            energy_store: 20 * inflow,
            energy_inflow: inflow,
            reserves,
            inventory: amounts(&[("kit".into(), KITS)]),
            inventory_grade: 1000,
            assets: assets.iter().map(|k| SeedAsset { kind: k.to_string(), precision: 1000 }).collect(),
            authorized,
            infrastructure: Amounts::new(),
            budgets: BTreeMap::new(),
        };
        sites.insert(site_name(i), site);
    }
    let spec = WorldSpec {
        schema: SCHEMA.into(),
        name: format!("network-{kind}-{nodes}-{seed}"),
        epoch: 100,
        resources,
        kinds,
        recipes,
        sites,
        links,
        hidden: Hidden::default(),
    };
    let demands = demands(&spec, seed);
    Ok(Network { spec, topology: kind.into(), demands })
}

/// Ticks at which something goes wrong, after the first campaign has begun.
pub const SHOCKS: [i64; 4] = [40, 160, 320, 640];

/// At every shock one site in 64, and at least one, loses a machine for good,
/// as many see one break down, as many roads close for a while, and one site
/// gets little energy. Planners are not told.
pub fn shocks(spec: &WorldSpec, seed: u64) -> Vec<Scheduled> {
    let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) ^ 0x5B0C);
    let sites: Vec<&String> = spec.sites.keys().collect();
    let mut out = vec![];
    for tick in SHOCKS {
        let mut add = |site: &str, what| out.push(Scheduled { tick, site: site.into(), what });
        for _ in 0..sites.len().div_ceil(64) {
            let mut machine = || {
                let site = *rng.pick(&sites);
                let makers: Vec<&String> = spec.sites[site]
                    .assets
                    .iter()
                    .map(|a| &a.kind)
                    .filter(|k| *k != "truck" && *k != "solar")
                    .collect();
                (site, rng.pick(&makers).to_string())
            };
            let (site, kind) = machine();
            add(site, Disturbance::AssetDestruction { kind, count: 1, max_generation: None });
            let (site, kind) = machine();
            add(site, Disturbance::AssetFailure { kind, count: 1 });
            let road = rng.pick(&spec.links);
            add(&road.from, Disturbance::LinkOutage { to: road.to.clone(), duration: 60 });
        }
        let dark = *rng.pick::<&String>(&sites);
        add(dark, Disturbance::EnergyDrought { ppm: 900_000, duration: 60 });
    }
    out
}
