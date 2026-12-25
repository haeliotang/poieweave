// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ICCR-III command line.

use poie_evolution::{experiments, fuzz, kernel::Entry, spec::WorldSpec, store};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  poie-evolution validate SPEC.json
  poie-evolution replay SPEC.json JOURNAL.jsonl
  poie-evolution metabolism STRATEGY FIRST_SEED COUNT HORIZON SHOCK_CYCLES [EVIDENCE_DIR]
  poie-evolution generations DEPTH CYCLES [EVIDENCE_DIR]
  poie-evolution fuzz FIRST_SEED COUNT STEPS EVIDENCE_DIR";

fn read<T: serde::de::DeserializeOwned>(path: &str) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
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
        ["generations", depth, cycles, rest @ ..] => {
            let out = rest.first().map(PathBuf::from);
            json(&experiments::generations(number(depth)?, number(cycles)?, out.as_deref()))
        }
        ["fuzz", first, count, steps, dir] => {
            json(&fuzz::campaign(&seeds(first, count)?, number(steps)?, Path::new(dir)))
        }
        _ => Err(USAGE.into()),
    }
}
