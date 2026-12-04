// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! N33 canonical DAG scheduler adapter: JSON in, JSON schedule out.

use poie_viability::scheduler::{schedule_tasks, schedule_tasks_with_capacity, ResourceRequirement, SchedulableTask};
use serde_json::json;

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: poie-s5v-n33-dag-schedule <graph.json>");
        std::process::exit(2);
    };
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        eprintln!("read failed: {error}");
        std::process::exit(2);
    });
    let input: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|error| {
        eprintln!("parse failed: {error}");
        std::process::exit(2);
    });
    let empty = Vec::new();
    let resources = input["resources"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect::<Vec<_>>();
    let tasks = input["tasks"].as_array().unwrap_or(&empty);
    let mut schedulable = Vec::new();
    for (index, task) in tasks.iter().enumerate() {
        let required = task["resources"]
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect::<Vec<_>>();
        let predecessors = task["predecessors"]
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .filter_map(|v| v.as_u64().map(|n| n as usize))
            .collect::<Vec<_>>();
        schedulable.push(SchedulableTask {
            plan_index: index,
            step_index: 0,
            process: task["id"].as_str().unwrap_or("task").to_string(),
            duration_s: task["duration_s"].as_f64().unwrap_or(1.0),
            requirement: ResourceRequirement::required(&required),
            predecessors,
        });
    }
    let capacities = input["capacities"]
        .as_array()
        .map(|values| values.iter().map(|value| value.as_u64().unwrap_or(1) as usize).collect::<Vec<_>>());
    let scheduled = match capacities {
        Some(capacities) => schedule_tasks_with_capacity(&schedulable, &resources, &capacities),
        None => schedule_tasks(&schedulable, &resources),
    };
    match scheduled {
        Ok(report) => {
            let steps = report
                .steps
                .iter()
                .map(|step| {
                    json!({
                        "id": step.process,
                        "start_s": step.start_s,
                        "end_s": step.end_s,
                        "resources": step.resources,
                    })
                })
                .collect::<Vec<_>>();
            println!("{}", json!({"ok":true,"steps":steps,"makespan_s":report.makespan_s}));
        }
        Err(error) => {
            println!("{}", json!({"ok":false,"error":format!("{error:?}")}));
            std::process::exit(1);
        }
    }
}
