// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! One network from birth to audit (Gate 11): a quiet campaign measured
//! against a proven bound, then a long run with things going wrong, stopped,
//! resumed, torn and replayed. Contract: `audit/iccr3/round57/DEFINITIONS.md`.

use crate::campaign::{campaign, timed, Campaign, Spent};
use crate::invariants::audit;
use crate::kernel::{canonical, Entry, World};
use crate::network::{demands, families, network, shocks, Network};
use crate::scale::{closure, impossible, used, Effort, Net, NEVER};
use crate::spec::WorldSpec;
use crate::store::{Checkpoint, DurableWorld};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

pub const EFFORT: Effort = Effort { rounds: 24, group: 2, limit: 120_000_000, queue: 150, region: 1024 };

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trial {
    pub topology: String,
    pub nodes: usize,
    pub seed: u64,
    /// Campaigns of the long run.
    pub campaigns: u64,
}

fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let mut file = BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
    serde_json::to_writer(&mut file, value).map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())
}

fn read<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<T, String> {
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Opens a journal; whatever it held belongs to another trial.
fn fresh(path: &Path, spec: &WorldSpec) -> Result<DurableWorld, String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => {}
    }
    DurableWorld::open(path, spec.clone())
}

fn violations(w: &World) -> usize {
    audit(w).len()
}

/// The size of a world, as planned in and as stored.
fn inventory(net: &Network, seen: &Net) -> Value {
    let spec = &net.spec;
    let makes = spec.recipes.values().filter(|r| !r.exports && !r.outputs.is_empty());
    let needs: usize = makes.clone().map(|r| r.inputs.len() * r.outputs.len()).sum();
    let local: usize = seen.spots.iter().flatten().map(|s| seen.recipes[s.recipe].inputs.len()).sum();
    json!({
        "assets": spec.sites.values().map(|s| s.assets.len()).sum::<usize>(),
        "processes": spec.recipes.len(),
        "authorizations": spec.sites.values().map(|s| s.authorized.len()).sum::<usize>(),
        "resource_types": spec.resources.len(),
        "families": families(net.spec.sites.len()),
        "recipe_dependencies": needs,
        // A good at a site needed for, or a road towards, a good at a site.
        "dependency_edges": local + seen.roads.len() * seen.goods.len(),
        "states": seen.stock.len(),
        "roads": spec.links.len(),
        "limits": seen.limits.len(),
        "customers": net.demands.len(),
    })
}

/// Runs everything, leaves the evidence in `dir` and returns what does not
/// depend on the clock. Seconds go to `timing.json`.
pub fn trial(of: &Trial, dir: &Path) -> Result<Value, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut spent = Spent::new();
    let mut counted = json!({});

    // A quiet campaign: nothing goes wrong but wear.
    let net = timed(&mut spent, "generate", || network(&of.topology, of.nodes, of.seed))?;
    write(&dir.join("spec.json"), &net.spec)?;
    write(&dir.join("demands.json"), &net.demands)?;
    let mut world = timed(&mut spent, "load", || fresh(&dir.join("journal.jsonl"), &net.spec))?;
    let seen = Net::of(&world.world);
    let size = inventory(&net, &seen);
    let (reached, never) = timed(&mut spent, "closure", || {
        let c = closure(&seen);
        let never = impossible(&seen, &c, &net.demands);
        (c.cost.iter().filter(|t| **t < NEVER).count(), never)
    });
    let (quiet, first) = campaign(&net.demands, &EFFORT, &mut world, &mut spent)?;
    world.commit()?;
    let (seen, plan) = first.ok_or("nobody wanted anything")?;
    let most = seen.limits.iter().zip(used(&seen, &plan)).filter(|(l, _)| !l.what.starts_with("energy"));
    let busiest = most.map(|(l, u)| ((u - l.first as i128).max(0) as f64 / l.rate as f64).ceil() as i64).max();
    let priced: Vec<(&String, i64)> =
        seen.limits.iter().zip(&quiet.bound.prices).filter(|(_, p)| **p > 0).map(|(l, p)| (&l.what, *p)).collect();
    write(
        &dir.join("bound.json"),
        &json!({"ticks": quiet.bound.ticks, "critical_path": quiet.bound.critical_path, "prices": priced,
            "impossible": never, "reached": reached}),
    )?;
    let served = quiet.runs.iter().map(|r| r.served).max().unwrap_or(0) - quiet.start;
    counted["quiet"] = summary(&quiet, &world.world);
    counted["quiet"]["ticks"] = json!(served);
    counted["quiet"]["bound"] = json!(quiet.bound.ticks);
    counted["quiet"]["critical_path"] = json!(quiet.bound.critical_path);
    counted["quiet"]["busiest_limit_ticks"] = json!(busiest);
    counted["quiet"]["impossible_before"] = json!(never.len());
    counted["quiet"]["reached_states"] = json!(reached);
    drop((world, seen, plan));

    // The same world, and things go wrong.
    let mut spec = net.spec.clone();
    spec.hidden.disturbances = shocks(&net.spec, of.seed);
    write(&dir.join("spec-long.json"), &spec)?;
    let mut long = fresh(&dir.join("journal-long.jsonl"), &spec)?;
    let (mut laps, mut asked) = (vec![], vec![]);
    let mut broken = 0;
    let mut stop = None;
    for lap in 0..of.campaigns {
        // Half way the process ends, and another goes on from the checkpoint.
        if lap == of.campaigns / 2 {
            long.commit()?;
            let path = dir.join("checkpoint.json");
            let of_now = timed(&mut spent, "checkpoint", || {
                let c = Checkpoint::of(&long.world);
                write(&path, &c).map(|_| c.state_sha256)
            })?;
            stop = Some(long.world.seq);
            let (at, file) = (long.world.seq, long.into_file());
            let back = timed(&mut spent, "resume", || read::<Checkpoint>(&path)?.resume(spec.clone()))?;
            if back.state.digest() != of_now || back.seq != at {
                return Err("the checkpoint is not the world that was stopped".into());
            }
            long = DurableWorld::go_on(back, file);
        }
        let wanted = demands(&spec, of.seed + 1000 * lap);
        asked.push(wanted.clone());
        let quick = Effort { rounds: 0, ..EFFORT };
        let mut local = Spent::new();
        let (c, _) = campaign(&wanted, &quick, &mut long, &mut local)?;
        *spent.entry("replan".into()).or_default() += local.get("replan").unwrap_or(&0.0);
        *spent.entry("long run".into()).or_default() += local.values().sum::<f64>();
        broken += violations(&long.world);
        laps.push(summary(&c, &long.world));
    }
    long.commit()?;
    write(&dir.join("demands-long.json"), &asked)?;
    let end = long.world.state.digest();
    counted["long"] = json!({"campaigns": laps, "violations": broken, "stopped_after": stop, "state": end});
    drop(long);

    // Everything again from the journal, whole and torn.
    let text = fs::read(dir.join("journal-long.jsonl")).map_err(|e| e.to_string())?;
    let again = timed(&mut spent, "replay", || DurableWorld::open(&dir.join("journal-long.jsonl"), spec.clone()))?;
    counted["long"]["replay_agrees"] = json!(again.world.state.digest() == end);
    counted["long"]["entries"] = json!(again.world.seq);
    drop(again);
    let torn = dir.join("torn.jsonl");
    let cut = text.len() * 2 / 3;
    fs::write(&torn, &text[..cut]).map_err(|e| e.to_string())?;
    let whole = text[..cut].iter().filter(|b| **b == b'\n').count();
    let mut back = timed(&mut spent, "recover", || DurableWorld::open(&torn, spec.clone()))?;
    let kept = back.world.seq as usize;
    for line in text.split(|b| *b == b'\n').skip(kept).filter(|l| !l.is_empty()) {
        let e: Entry = serde_json::from_slice(line).map_err(|e| e.to_string())?;
        if back.stage(e.command.clone())? != e {
            return Err("the torn journal went on differently".into());
        }
    }
    back.commit()?;
    counted["long"]["torn"] = json!({"lines": whole, "recovered": kept, "agrees": back.world.state.digest() == end});
    drop(back);
    fs::remove_file(&torn).map_err(|e| e.to_string())?;
    write(&dir.join("timing.json"), &spent)?;
    counted["size"] = size;
    counted["of"] = serde_json::to_value(of).map_err(|e| e.to_string())?;
    let counts: Value = serde_json::from_str(&canonical(&counted)).map_err(|e| e.to_string())?;
    Ok(counts)
}

/// Only the quiet campaign, planned with another effort: how much it matters
/// that the planner sees how crowded things are.
pub fn quiet(of: &Trial, queue: i64) -> Result<Value, String> {
    let net = network(&of.topology, of.nodes, of.seed)?;
    let mut world = World::new(net.spec.clone())?;
    let effort = Effort { rounds: 0, queue, ..EFFORT };
    let (c, _) = campaign(&net.demands, &effort, &mut world, &mut Spent::new())?;
    let served = c.runs.iter().map(|r| r.served).max().unwrap_or(0) - c.start;
    Ok(json!({"ticks": served, "met": c.met, "plans": c.plans, "settled": c.settled,
        "limited_plans": c.limited, "group": c.group, "violations": violations(&world)}))
}

fn summary(c: &Campaign, w: &World) -> Value {
    let sum = |f: &dyn Fn(&crate::campaign::Ran) -> u64| c.runs.iter().map(f).sum::<u64>();
    json!({
        "start": c.start,
        "end": w.state.tick,
        "wanted": c.wanted,
        "met": c.met,
        "impossible": c.impossible.iter().map(|d| d.pieces).sum::<i64>(),
        "unresolved": c.unresolved.iter().map(|d| d.pieces).sum::<i64>(),
        "plans": c.plans,
        "disturbed": c.disturbed,
        "settled": c.settled,
        "limited_plans": c.limited,
        "most_pieces_at_once": c.group,
        "jobs": sum(&|r| r.jobs),
        "trips": sum(&|r| r.trips),
        "repairs": sum(&|r| r.repairs),
        "aborted": sum(&|r| r.aborted),
        "jobs_at_once": c.runs.iter().map(|r| r.most_jobs_at_once).max(),
        "trips_at_once": c.runs.iter().map(|r| r.most_trips_at_once).max(),
        "violations": violations(w),
        "entries": w.seq,
        "state": w.state.digest(),
    })
}
