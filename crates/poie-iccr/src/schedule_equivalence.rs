// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 7 slice: pre-declared legal-trace equivalence for non-deterministic
//! scheduling. Two schedules are equivalent only when task identity, process,
//! duration, assets, precedence and per-asset non-overlap agree.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScheduledTask {
    pub id: String,
    pub process: String,
    pub start_s: f64,
    pub end_s: f64,
    pub assets: Vec<String>,
}

fn check_capacity(tasks: &[ScheduledTask], capacity: usize) -> Result<(), String> {
    let mut assets: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
    for task in tasks {
        for asset in &task.assets {
            assets.entry(asset.as_str()).or_default().push((task.start_s, task.end_s));
        }
    }
    for (asset, mut intervals) in assets {
        intervals.sort_by(|left, right| left.0.total_cmp(&right.0));
        let mut active: Vec<f64> = Vec::new();
        for (start, end) in intervals {
            active.retain(|finish| *finish > start + 1e-9);
            active.push(end);
            if active.len() > capacity {
                return Err(format!("asset {asset} exceeds capacity {capacity}"));
            }
        }
    }
    Ok(())
}

/// Legal equivalence: same task set, process, duration, asset sets; identical
/// dependency graph respected; per-asset capacity respected on both sides.
pub fn legally_equivalent(
    left: &[ScheduledTask],
    right: &[ScheduledTask],
    dependencies: &BTreeMap<String, Vec<String>>,
    capacity: usize,
) -> Result<(), String> {
    let left_map: BTreeMap<&str, &ScheduledTask> = left.iter().map(|task| (task.id.as_str(), task)).collect();
    let right_map: BTreeMap<&str, &ScheduledTask> = right.iter().map(|task| (task.id.as_str(), task)).collect();
    if left_map.len() != left.len() || right_map.len() != right.len() {
        return Err("duplicate task id".into());
    }
    if left_map.keys().collect::<Vec<_>>() != right_map.keys().collect::<Vec<_>>() {
        return Err("task identity sets differ".into());
    }
    for (id, left_task) in &left_map {
        let right_task = right_map.get(id).expect("same keys");
        if left_task.process != right_task.process {
            return Err(format!("task {id}: process differs"));
        }
        if (left_task.end_s - left_task.start_s - (right_task.end_s - right_task.start_s)).abs() > 1e-9 {
            return Err(format!("task {id}: duration differs"));
        }
        let mut left_assets = left_task.assets.clone();
        left_assets.sort();
        let mut right_assets = right_task.assets.clone();
        right_assets.sort();
        if left_assets != right_assets {
            return Err(format!("task {id}: assets differ"));
        }
    }
    for tasks in [left, right] {
        check_capacity(tasks, capacity)?;
        for (task, predecessors) in dependencies {
            let Some(current) = tasks.iter().find(|candidate| candidate.id == *task) else {
                return Err(format!("dependency target {task} missing"));
            };
            for predecessor in predecessors {
                let Some(previous) = tasks.iter().find(|candidate| candidate.id == *predecessor) else {
                    return Err(format!("dependency predecessor {predecessor} missing"));
                };
                if previous.end_s > current.start_s + 1e-9 {
                    return Err(format!("precedence {} -> {task} violated", predecessor));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, start: f64, assets: &[&str]) -> ScheduledTask {
        ScheduledTask {
            id: id.into(),
            process: id.into(),
            start_s: start,
            end_s: start + 10.0,
            assets: assets.iter().map(|asset| asset.to_string()).collect(),
        }
    }

    #[test]
    fn reordering_independent_tasks_is_equivalent() {
        let dependencies = BTreeMap::new();
        let first = vec![task("a", 0.0, &["robot"]), task("b", 10.0, &["robot"])];
        let second = vec![task("b", 0.0, &["robot"]), task("a", 10.0, &["robot"])];
        assert!(legally_equivalent(&first, &second, &dependencies, 1).is_ok());
    }

    #[test]
    fn violating_precedence_is_not_equivalent() {
        let dependencies = BTreeMap::from([("b".to_string(), vec!["a".to_string()])]);
        let first = vec![task("a", 0.0, &["robot"]), task("b", 10.0, &["robot"])];
        let second = vec![task("b", 0.0, &["robot"]), task("a", 10.0, &["robot"])];
        assert!(legally_equivalent(&first, &second, &dependencies, 1).is_err());
    }

    #[test]
    fn overlapping_capacity_usage_is_not_equivalent() {
        let dependencies = BTreeMap::new();
        let first = vec![task("a", 0.0, &["robot"]), task("b", 10.0, &["robot"])];
        let second = vec![task("a", 0.0, &["robot"]), task("b", 2.0, &["robot"])];
        assert!(legally_equivalent(&first, &second, &dependencies, 1).is_err());
    }
}
