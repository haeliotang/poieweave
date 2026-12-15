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

    fn random_case(seed: u64) -> (Vec<ScheduledTask>, Vec<ScheduledTask>, BTreeMap<String, Vec<String>>) {
        let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            state
        };
        let nodes = 4 + (next() % 5) as usize;
        let mut parents: Vec<Vec<usize>> = vec![Vec::new(); nodes];
        let mut dependencies: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (index, list) in parents.iter_mut().enumerate().skip(1) {
            let parent = (next() as usize) % index;
            list.push(parent);
            dependencies.insert(format!("t{index}"), vec![format!("t{parent}")]);
        }
        let durations: Vec<f64> = (0..nodes).map(|_| 1.0 + (next() % 3) as f64).collect();
        let assets: Vec<&str> = (0..nodes).map(|_| if next() % 2 == 0 { "a" } else { "b" }).collect();
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes];
        for (child, list) in parents.iter().enumerate() {
            for parent in list {
                children[*parent].push(child);
            }
        }
        let schedule_from = |next: &mut dyn FnMut() -> u64| -> Vec<ScheduledTask> {
            let mut indegree: Vec<usize> = parents.iter().map(|list| list.len()).collect();
            let mut ready: Vec<usize> = (0..nodes).filter(|index| indegree[*index] == 0).collect();
            let mut order = Vec::new();
            while !ready.is_empty() {
                let index = (next() as usize) % ready.len();
                let node = ready.swap_remove(index);
                order.push(node);
                for child in &children[node] {
                    indegree[*child] -= 1;
                    if indegree[*child] == 0 {
                        ready.push(*child);
                    }
                }
            }
            let mut cursor = 0.0;
            let mut tasks = Vec::new();
            for node in order {
                let start = cursor;
                let end = start + durations[node];
                cursor = end;
                tasks.push(ScheduledTask {
                    id: format!("t{node}"),
                    process: format!("p{node}"),
                    start_s: start,
                    end_s: end,
                    assets: vec![assets[node].to_string()],
                });
            }
            tasks
        };
        let first = schedule_from(&mut next);
        let second = schedule_from(&mut next);
        (first, second, dependencies)
    }

    #[test]
    fn random_legal_schedules_are_equivalent() {
        for seed in 1..=8u64 {
            let (first, second, dependencies) = random_case(seed);
            assert!(
                legally_equivalent(&first, &second, &dependencies, 1).is_ok(),
                "seed {seed}: legal reorderings must be equivalent"
            );
        }
    }

    #[test]
    fn random_illegal_schedules_are_rejected() {
        for seed in 1..=8u64 {
            let (first, _second, dependencies) = random_case(seed);
            let (child, parent) = dependencies
                .iter()
                .next()
                .and_then(|(child, list)| list.first().map(|parent| (child.clone(), parent.clone())))
                .expect("at least one dependency");
            let mut illegal = first.clone();
            let child_duration = illegal.iter().find(|task| task.id == child).expect("child").end_s
                - illegal.iter().find(|task| task.id == child).expect("child").start_s;
            let parent_duration = illegal.iter().find(|task| task.id == parent).expect("parent").end_s
                - illegal.iter().find(|task| task.id == parent).expect("parent").start_s;
            for task in &mut illegal {
                if task.id == child {
                    task.start_s = 0.0;
                    task.end_s = child_duration;
                } else if task.id == parent {
                    task.start_s = child_duration + 1.0;
                    task.end_s = child_duration + 1.0 + parent_duration;
                }
            }
            assert!(
                legally_equivalent(&first, &illegal, &dependencies, 1).is_err(),
                "seed {seed}: illegal schedule must be rejected"
            );
        }
    }
}
