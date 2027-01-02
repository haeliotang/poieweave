// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-III command line.

use poie_evolution::{
    discover, evolve, experiments, federation, fuzz, goals,
    kernel::{Command, Entry},
    plant, rate, renewal, seeds,
    spec::WorldSpec,
    store, sustain, trial,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  poie-evolution validate SPEC.json
  poie-evolution replay SPEC.json JOURNAL.jsonl
  poie-evolution verify CERTIFICATES.jsonl
  poie-evolution rerun SCRIPTS.jsonl
  poie-evolution causality FIRST_SEED COUNT DEPTH [EVIDENCE_DIR]
  poie-evolution crashes FIRST_SEED COUNT STEPS SCRATCH_DIR [limited-fuzz]
  poie-evolution goals FIRST_SEED COUNT
  poie-evolution discover PROBLEMS.jsonl
  poie-evolution check-plans PROPOSALS.jsonl
  poie-evolution evolve crowded|roomy FIRST_SEED COUNT CYCLES [EVIDENCE_DIR]
  poie-evolution federate ORGANISATIONS SITES even|uneven SHOCKS FIRST_SEED COUNT CYCLES [EVIDENCE_DIR]
  poie-evolution seed-problems FIRST_SEED COUNT
  poie-evolution seed-search PROBLEMS.jsonl STATE_LIMIT
  poie-evolution seed-trials PROBLEMS.jsonl ANSWERS.jsonl STATE_LIMIT
  poie-evolution metabolism STRATEGY FIRST_SEED COUNT HORIZON SHOCK_CYCLES [EVIDENCE_DIR]
  poie-evolution generations DEPTH CYCLES [EVIDENCE_DIR]
  poie-evolution plant-metabolism STRATEGY FIRST_SEED COUNT HORIZON SHOCK_CYCLES [EVIDENCE_DIR]
  poie-evolution plant-generations DEPTH CYCLES [EVIDENCE_DIR]
  poie-evolution plant-evolve crowded|roomy FIRST_SEED COUNT CYCLES [EVIDENCE_DIR]
  poie-evolution plant-federate ORGANISATIONS SITES even|uneven SHOCKS FIRST_SEED COUNT CYCLES [EVIDENCE_DIR]
  poie-evolution sustain worlds dev|grid|cases|lean|shop|plant DIR
  poie-evolution sustain analyse|lemmas DIR K STATE_LIMIT
  poie-evolution sustain check|replay|endure SPEC.json LASSO.json LAPS
  poie-evolution sustain renew SPEC.json ROUND.json ROUNDS
  poie-evolution sustain twin SPEC.json LASSO.json TICKS SEED free|every
  poie-evolution sustain rate-check SPEC.json BOUND.json
  poie-evolution sustain rate-audit SPEC.json LASSO.json TICKS
  poie-evolution sustain rate-rough FIRST_SEED COUNT TICKS whole|careless
  poie-evolution scale TOPOLOGY NODES SEED CAMPAIGNS DIR
  poie-evolution scale TOPOLOGY NODES SEED quiet QUEUE_PERCENT
  poie-evolution fuzz|deep-fuzz|limited-fuzz FIRST_SEED COUNT STEPS EVIDENCE_DIR";

#[derive(serde::Deserialize)]
struct Certificate {
    /// World digest known to the verifier, never taken from the prover.
    trusted: String,
    spec: WorldSpec,
    entries: Vec<Entry>,
    checkpoint: store::Checkpoint,
}

#[derive(serde::Deserialize)]
struct Proposal {
    problem: goals::Problem,
    commands: Vec<Command>,
}

fn read<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

/// One JSON value per line.
fn lines<T: serde::de::DeserializeOwned>(path: &str) -> Result<Vec<T>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    text.lines().map(|l| serde_json::from_str(l).map_err(|e| format!("{path}: {e}"))).collect()
}

fn number(arg: &str) -> Result<i64, String> {
    arg.parse().map_err(|_| format!("{arg} is not a number"))
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch(args: &[&str]) -> Result<String, String> {
    let seeds = |first: &str, count: &str| -> Result<Vec<u64>, String> {
        let first = number(first)? as u64;
        Ok((first..first + number(count)? as u64).collect())
    };
    match args {
        ["validate", spec] => read::<WorldSpec>(spec)?.validate().map(|_| "valid".into()),
        ["replay", spec, journal] => {
            let text = std::fs::read_to_string(journal).map_err(|e| format!("{journal}: {e}"))?;
            let entries: Result<Vec<Entry>, _> = text.lines().map(serde_json::from_str).collect();
            let world = store::replay(read(spec)?, &entries.map_err(|e| e.to_string())?)?;
            Ok(format!("replayed {} entries, state {}", world.seq, world.state.digest()))
        }
        ["scale", kind, nodes, seed, rest @ ..] => {
            let mut of = trial::Trial {
                topology: kind.to_string(),
                nodes: number(nodes)? as usize,
                seed: number(seed)? as u64,
                campaigns: 0,
            };
            match rest {
                ["quiet", queue] => json(&trial::quiet(&of, number(queue)?)?),
                [campaigns, dir] => {
                    of.campaigns = number(campaigns)? as u64;
                    json(&trial::trial(&of, Path::new(dir))?)
                }
                _ => Err(USAGE.into()),
            }
        }
        ["verify", path] => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            // One verdict per line; a certificate that does not parse is refused.
            let verdict = |line: &str| {
                let c: Certificate = serde_json::from_str(line).map_err(|e| e.to_string())?;
                store::verify(&c.trusted, c.spec, &c.entries, &c.checkpoint).map(|w| w.state.digest())
            };
            let verdicts = text.lines().map(|line| match verdict(line) {
                Ok(state) => format!("accepted {state}"),
                Err(why) => format!("rejected {}", why.replace('\n', " ")),
            });
            Ok(verdicts.collect::<Vec<_>>().join("\n"))
        }
        ["rerun", path] => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let line = |c: &fuzz::Case| serde_json::to_string(c).map_err(|e| e.to_string());
            Ok(fuzz::rerun(&text)?.iter().map(line).collect::<Result<Vec<_>, _>>()?.join("\n"))
        }
        ["causality", first, count, depth, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            json(&experiments::causality(&seeds(first, count)?, number(depth)?, out.as_deref()))
        }
        ["crashes", first, count, steps, dir, rest @ ..] => {
            let mode = fuzz::Mode::of(rest.first().unwrap_or(&"deep-fuzz")).ok_or(USAGE)?;
            json(&fuzz::crashes(&seeds(first, count)?, number(steps)?, mode, Path::new(dir))?)
        }
        ["goals", first, count] => {
            let line = |seed: &u64| serde_json::to_string(&goals::problem(*seed)).map_err(|e| e.to_string());
            Ok(seeds(first, count)?.iter().map(line).collect::<Result<Vec<_>, _>>()?.join("\n"))
        }
        ["discover", path] => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let problems: Result<Vec<goals::Problem>, _> = text.lines().map(serde_json::from_str).collect();
            let found = experiments::parallel(&problems.map_err(|e| e.to_string())?, discover::solve);
            let line = |d: Result<discover::Discovery, String>| serde_json::to_string(&d?).map_err(|e| e.to_string());
            Ok(found.into_iter().map(line).collect::<Result<Vec<_>, _>>()?.join("\n"))
        }
        ["seed-problems", first, count] => {
            let line = |seed: &u64| serde_json::to_string(&seeds::problem(*seed)).map_err(|e| e.to_string());
            Ok(seeds(first, count)?.iter().map(line).collect::<Result<Vec<_>, _>>()?.join("\n"))
        }
        ["seed-search", problems, limit] => {
            let limit = number(limit)? as usize;
            let found = experiments::parallel(&lines::<seeds::SeedProblem>(problems)?, |p| p.answer(limit));
            let line = |a: Result<seeds::Answer, String>| serde_json::to_string(&a?).map_err(|e| e.to_string());
            Ok(found.into_iter().map(line).collect::<Result<Vec<_>, _>>()?.join("\n"))
        }
        ["seed-trials", problems, answers, limit] => {
            let limit = number(limit)? as usize;
            let tasks: Vec<_> =
                lines::<seeds::SeedProblem>(problems)?.into_iter().zip(lines::<seeds::Answer>(answers)?).collect();
            let found = experiments::parallel(&tasks, |(p, a)| {
                let seed = p.id.parse().map_err(|_| "ids are numbers")?;
                if p.id == a.id {
                    seeds::trials(p, a, seed, limit)
                } else {
                    Err("answers belong to other problems".to_string())
                }
            });
            let trials = found.into_iter().collect::<Result<Vec<_>, _>>()?.concat();
            let line = |t: &seeds::Trial| serde_json::to_string(t).map_err(|e| e.to_string());
            Ok(trials.iter().map(line).collect::<Result<Vec<_>, _>>()?.join("\n"))
        }
        ["check-plans", path] => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let verdict = |line: &str| {
                let p: Proposal = serde_json::from_str(line).map_err(|e| e.to_string())?;
                discover::check(&p.problem, &p.commands)
            };
            let verdicts = text.lines().map(|line| match verdict(line) {
                Ok(()) => "accepted".to_string(),
                Err(why) => format!("rejected {}", why.replace('\n', " ")),
            });
            Ok(verdicts.collect::<Vec<_>>().join("\n"))
        }
        ["evolve", room @ ("crowded" | "roomy"), first, count, cycles, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            json(&evolve::tournament(&seeds(first, count)?, *room == "crowded", number(cycles)?, out.as_deref()))
        }
        ["plant-evolve", room @ ("crowded" | "roomy"), first, count, cycles, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            let crowded = *room == "crowded";
            json(&evolve::tournament_in(
                &plant::EVOLVING,
                &seeds(first, count)?,
                crowded,
                number(cycles)?,
                out.as_deref(),
            ))
        }
        [verb @ ("federate" | "plant-federate"), organisations, sites, endowment @ ("even" | "uneven"), shocks, first, count, cycles, rest @ ..] =>
        {
            let realm = if *verb == "federate" { &federation::SHOPS } else { &plant::PLANTS };
            let out = rest.first().map(PathBuf::from);
            let organisations: Vec<&str> = organisations.split(',').collect();
            let shocks: Vec<&str> = shocks.split(',').collect();
            if let Some(o) = organisations.iter().find(|o| !federation::ORGANISATIONS.contains(o)) {
                return Err(format!("unknown organisation {o}"));
            }
            if let Some(x) = shocks.iter().find(|x| !federation::SHOCKS.contains(x)) {
                return Err(format!("unknown shock {x}"));
            }
            json(&federation::campaign_in(
                realm,
                &organisations,
                number(sites)? as usize,
                endowment,
                &shocks,
                &seeds(first, count)?,
                number(cycles)?,
                out.as_deref(),
            ))
        }
        ["sustain", "worlds", set, dir] => {
            for (name, spec) in sustain::worlds(set)? {
                let at = std::path::Path::new(dir).join(&name);
                std::fs::create_dir_all(&at).map_err(|e| e.to_string())?;
                std::fs::write(at.join("spec.json"), json(&spec)? + "\n").map_err(|e| e.to_string())?;
            }
            Ok(format!("wrote {set}"))
        }
        ["sustain", "analyse", dir, k, limit] => {
            let mut names: Vec<_> =
                std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
            names.retain(|p| p.join("spec.json").exists());
            names.sort();
            let (k, limit) = (number(k)?, number(limit)? as usize);
            let work = std::sync::Mutex::new(names.iter());
            let failed = std::sync::Mutex::new(vec![]);
            std::thread::scope(|scope| {
                for _ in 0..6 {
                    scope.spawn(|| loop {
                        let Some(path) = work.lock().unwrap().next() else { break };
                        let run = || -> Result<(), String> {
                            let spec: WorldSpec = read(path.join("spec.json").to_str().unwrap())?;
                            let found = sustain::analyse(&spec, k, limit)?;
                            std::fs::write(path.join("analysis.json"), json(&found)? + "\n").map_err(|e| e.to_string())
                        };
                        if let Err(e) = run() {
                            failed.lock().unwrap().push(format!("{}: {e}", path.display()));
                        }
                    });
                }
            });
            let failed = failed.into_inner().unwrap();
            if failed.is_empty() {
                Ok(format!("analysed {}", names.len()))
            } else {
                Err(failed.join("\n"))
            }
        }
        ["sustain", "check", spec, lasso, laps] => {
            let proof =
                sustain::check_lasso(&read::<WorldSpec>(spec)?, &read::<sustain::Lasso>(lasso)?, number(laps)?)?;
            json(&proof)
        }
        ["sustain", "lemmas", dir, k, limit] => {
            let mut names: Vec<_> =
                std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
            names.retain(|p| p.join("spec.json").exists());
            names.sort();
            let (k, limit) = (number(k)?, number(limit)? as usize);
            let work = std::sync::Mutex::new(names.iter());
            let total = std::sync::Mutex::new((0usize, 0usize, 0usize, vec![]));
            std::thread::scope(|scope| {
                for _ in 0..6 {
                    scope.spawn(|| loop {
                        let Some(path) = work.lock().unwrap().next() else { break };
                        let found = read::<WorldSpec>(path.join("spec.json").to_str().unwrap())
                            .and_then(|spec| sustain::lemmas(&spec, k, limit));
                        let mut sum = total.lock().unwrap();
                        match found {
                            Ok((pairs, richer, bad)) => {
                                sum.0 += 1;
                                sum.1 += pairs;
                                sum.2 += richer;
                                sum.3.extend(bad.into_iter().map(|b| format!("{}: {b}", path.display())));
                            }
                            Err(e) => sum.3.push(format!("{}: {e}", path.display())),
                        }
                    });
                }
            });
            let (worlds, pairs, richer, violations) = total.into_inner().unwrap();
            json(&serde_json::json!({"worlds": worlds, "states_of_one_shape_compared": pairs,
                "moves_replayed_with_more_stock": richer, "violations": violations}))
        }
        ["sustain", "rate-check", spec, bound] => {
            json(&rate::check(&read::<WorldSpec>(spec)?, &read::<rate::Bound>(bound)?)?)
        }
        ["sustain", "twin", spec, lasso, ticks, seed, set @ ("free" | "every")] => {
            let (spec, lasso) = (read::<WorldSpec>(spec)?, read::<sustain::Lasso>(lasso)?);
            let (compared, difference) =
                sustain::twin(&spec, &lasso, number(ticks)?, number(seed)? as u64, *set == "every")?;
            json(&serde_json::json!({"compared": compared, "difference": difference}))
        }
        ["sustain", "rate-audit", spec, lasso, ticks] => {
            json(&rate::audit(&read::<WorldSpec>(spec)?, &read::<sustain::Lasso>(lasso)?, number(ticks)?)?)
        }
        ["sustain", "rate-rough", first, count, ticks, slack @ ("whole" | "careless")] => {
            let (mut sum, mut worlds) = (rate::Audit::default(), std::collections::BTreeMap::new());
            for seed in seeds(first, count)? {
                let one = rate::audit_rough(seed, number(ticks)?, *slack == "whole")?;
                sum.ticks += one.ticks;
                sum.checks += one.checks;
                sum.exported += one.exported;
                sum.tight.extend(one.tight);
                for row in one.broken.into_keys() {
                    *sum.broken.entry(row).or_default() += 1;
                }
                *worlds.entry("run").or_insert(0) += 1;
            }
            json(&serde_json::json!({"worlds": worlds["run"], "ticks": sum.ticks, "exported": sum.exported,
                "checks": sum.checks, "tight": sum.tight, "worlds_that_break": sum.broken}))
        }
        ["sustain", "renew", spec, round, most, rest @ ..] => {
            let careless = rest == ["careless"];
            json(&renewal::search(&read(spec)?, &read(round)?, number(most)?, careless)?)
        }
        ["sustain", "endure", spec, lasso, most] => {
            let spec = read::<WorldSpec>(spec)?;
            let (laps, units, ticks, refusal) = sustain::endure(&spec, &read::<sustain::Lasso>(lasso)?, number(most)?)?;
            json(&serde_json::json!({"laps": laps, "units": units, "ticks": ticks, "refusal": refusal}))
        }
        ["sustain", "replay", spec, lasso, laps] => Ok(
            match sustain::replay(&read::<WorldSpec>(spec)?, &read::<sustain::Lasso>(lasso)?, number(laps)?, false) {
                Ok(proof) => json(&proof)?,
                Err(why) => format!("{{\"refused\": {:?}}}", why),
            },
        ),
        ["metabolism", strategy, first, count, horizon, shock, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            json(&experiments::metabolism(
                strategy,
                &seeds(first, count)?,
                number(horizon)?,
                number(shock)?,
                out.as_deref(),
            ))
        }
        ["plant-metabolism", strategy, first, count, horizon, shock, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            json(&plant::metabolism(strategy, &seeds(first, count)?, number(horizon)?, number(shock)?, out.as_deref()))
        }
        ["plant-generations", depth, cycles, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            json(&plant::generations(number(depth)?, number(cycles)?, out.as_deref()))
        }
        ["generations", depth, cycles, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            json(&experiments::generations(number(depth)?, number(cycles)?, out.as_deref()))
        }
        [mode, first, count, steps, dir] if fuzz::Mode::of(mode).is_some() => {
            let mode = fuzz::Mode::of(mode).ok_or(USAGE)?;
            json(&fuzz::campaign(&seeds(first, count)?, number(steps)?, mode, Path::new(dir)))
        }
        _ => Err(USAGE.into()),
    }
}
