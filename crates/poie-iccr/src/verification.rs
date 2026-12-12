// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 7 slice: structural comparison of a native run snapshot against the
//! independent reference executor output, plus minimal counterexample support.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CreatedRecord {
    pub id: String,
    pub parents: Vec<String>,
    pub at_s: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OccupancyRecord {
    pub process: String,
    pub assets: Vec<String>,
    pub start_s: f64,
    pub end_s: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NativeSnapshot {
    pub created: Vec<CreatedRecord>,
    pub firings: Vec<String>,
    pub inventory: BTreeMap<String, f64>,
    pub energy_j: f64,
    pub occupancy: Vec<OccupancyRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mismatch {
    pub field: String,
    pub detail: String,
}

impl NativeSnapshot {
    pub fn from_reference(value: &Value) -> Result<NativeSnapshot, String> {
        let created = value
            .get("created")
            .and_then(Value::as_array)
            .ok_or("missing created")?
            .iter()
            .map(|entry| {
                Ok(CreatedRecord {
                    id: entry.get("id").and_then(Value::as_str).ok_or("created id")?.to_string(),
                    parents: entry
                        .get("parents")
                        .and_then(Value::as_array)
                        .map(|parents| parents.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default(),
                    at_s: entry.get("at_s").and_then(Value::as_f64).unwrap_or(0.0),
                })
            })
            .collect::<Result<Vec<_>, &str>>()?;
        let firings = value
            .get("firings")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("process").and_then(Value::as_str).map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let inventory = value
            .get("inventory")
            .and_then(Value::as_object)
            .map(|object| {
                object.iter().filter_map(|(key, value)| value.as_f64().map(|value| (key.clone(), value))).collect()
            })
            .unwrap_or_default();
        let energy_j = value.get("energy_j").and_then(Value::as_f64).unwrap_or(0.0);
        let occupancy = value
            .get("occupancy")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|entry| OccupancyRecord {
                        process: entry.get("process").and_then(Value::as_str).unwrap_or("").to_string(),
                        assets: entry
                            .get("assets")
                            .and_then(Value::as_array)
                            .map(|assets| assets.iter().filter_map(Value::as_str).map(str::to_string).collect())
                            .unwrap_or_default(),
                        start_s: entry.get("start_s").and_then(Value::as_f64).unwrap_or(0.0),
                        end_s: entry.get("end_s").and_then(Value::as_f64).unwrap_or(0.0),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(NativeSnapshot { created, firings, inventory, energy_j, occupancy })
    }
}

pub fn compare_snapshots(actual: &NativeSnapshot, reference: &NativeSnapshot) -> Vec<Mismatch> {
    let mut mismatches = Vec::new();
    if actual.created.len() != reference.created.len() {
        mismatches.push(Mismatch {
            field: "created.len".into(),
            detail: format!("{} != {}", actual.created.len(), reference.created.len()),
        });
    }
    for (index, (left, right)) in actual.created.iter().zip(&reference.created).enumerate() {
        if left.id != right.id {
            mismatches.push(Mismatch {
                field: format!("created[{index}].id"),
                detail: format!("{} != {}", left.id, right.id),
            });
        }
        if left.parents != right.parents {
            mismatches.push(Mismatch {
                field: format!("created[{index}].parents"),
                detail: format!("{:?} != {:?}", left.parents, right.parents),
            });
        }
        if (left.at_s - right.at_s).abs() > 1e-9 {
            mismatches.push(Mismatch {
                field: format!("created[{index}].at_s"),
                detail: format!("{} != {}", left.at_s, right.at_s),
            });
        }
    }
    if actual.firings != reference.firings {
        mismatches.push(Mismatch {
            field: "firings".into(),
            detail: format!("{:?} != {:?}", actual.firings, reference.firings),
        });
    }
    for (resource, expected) in &reference.inventory {
        let observed = actual.inventory.get(resource).copied().unwrap_or(0.0);
        if (observed - expected).abs() > 1e-9 {
            mismatches
                .push(Mismatch { field: format!("inventory.{resource}"), detail: format!("{observed} != {expected}") });
        }
    }
    if (actual.energy_j - reference.energy_j).abs() > 1e-9 {
        mismatches.push(Mismatch {
            field: "energy_j".into(),
            detail: format!("{} != {}", actual.energy_j, reference.energy_j),
        });
    }
    if actual.occupancy.len() != reference.occupancy.len() {
        mismatches.push(Mismatch {
            field: "occupancy.len".into(),
            detail: format!("{} != {}", actual.occupancy.len(), reference.occupancy.len()),
        });
    }
    for (index, (left, right)) in actual.occupancy.iter().zip(&reference.occupancy).enumerate() {
        if left.process != right.process {
            mismatches.push(Mismatch {
                field: format!("occupancy[{index}].process"),
                detail: format!("{} != {}", left.process, right.process),
            });
        }
        let mut left_assets = left.assets.clone();
        left_assets.sort();
        let mut right_assets = right.assets.clone();
        right_assets.sort();
        if left_assets != right_assets {
            mismatches.push(Mismatch {
                field: format!("occupancy[{index}].assets"),
                detail: format!("{left_assets:?} != {right_assets:?}"),
            });
        }
        if (left.start_s - right.start_s).abs() > 1e-9 || (left.end_s - right.end_s).abs() > 1e-9 {
            mismatches.push(Mismatch {
                field: format!("occupancy[{index}].interval"),
                detail: format!("[{},{}] != [{},{}]", left.start_s, left.end_s, right.start_s, right.end_s),
            });
        }
    }
    mismatches
}
