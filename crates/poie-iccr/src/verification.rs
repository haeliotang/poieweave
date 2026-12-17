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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub provides: Vec<String>,
    pub health: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RepairRecord {
    pub id: String,
    pub kind: String,
    pub at_s: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NativeSnapshot {
    pub created: Vec<CreatedRecord>,
    pub firings: Vec<String>,
    pub inventory: BTreeMap<String, f64>,
    pub energy_j: f64,
    pub occupancy: Vec<OccupancyRecord>,
    #[serde(default)]
    pub assets: Vec<AssetRecord>,
    #[serde(default)]
    pub capabilities: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub repaired: Vec<RepairRecord>,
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
        let mut assets: Vec<AssetRecord> = value
            .get("assets")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .map(|entry| AssetRecord {
                        id: entry.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                        kind: entry.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
                        status: entry.get("status").and_then(Value::as_str).unwrap_or("").to_string(),
                        provides: entry
                            .get("provides")
                            .and_then(Value::as_array)
                            .map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect())
                            .unwrap_or_default(),
                        health: (entry.get("health").and_then(Value::as_f64).unwrap_or(1.0) * 1_000_000.0) as u64,
                    })
                    .collect()
            })
            .unwrap_or_default();
        assets.sort_by(|left, right| left.id.cmp(&right.id));
        let mut capabilities: BTreeMap<String, Vec<String>> = BTreeMap::new();
        if let Some(map) = value.get("capabilities").and_then(Value::as_object) {
            for (capability, providers) in map {
                let mut providers: Vec<String> = providers
                    .as_array()
                    .map(|items| items.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                providers.sort();
                capabilities.insert(capability.clone(), providers);
            }
        }
        let repaired: Vec<RepairRecord> = value
            .get("repaired")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .map(|entry| RepairRecord {
                        id: entry.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                        kind: entry.get("kind").and_then(Value::as_str).unwrap_or("").to_string(),
                        at_s: entry.get("at_s").and_then(Value::as_f64).unwrap_or(0.0),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(NativeSnapshot { created, firings, inventory, energy_j, occupancy, assets, capabilities, repaired })
    }
}

/// Builds the canonical final asset and capability view from a native outcome
/// plus its model. Health is stored in micro-units to keep ordering exact.
pub fn canonical_asset_snapshot(
    native: &poie_viability::engine::NativeEngineOutcome,
    model: &poie_ontology::model::Model,
) -> (Vec<AssetRecord>, BTreeMap<String, Vec<String>>) {
    let mut states: BTreeMap<String, (String, String, Vec<String>, f64)> = BTreeMap::new();
    for (id, asset) in &model.assets {
        let health = model.asset_health.get(id).map(|entry| entry.health).unwrap_or(1.0);
        states.insert(
            id.clone(),
            (
                asset.kind.clone(),
                match asset.status {
                    poie_ontology::model::AssetStatus::Available => "available".into(),
                    poie_ontology::model::AssetStatus::Failed => "failed".into(),
                    poie_ontology::model::AssetStatus::Degraded => "degraded".into(),
                    poie_ontology::model::AssetStatus::Unknown => "unknown".into(),
                },
                asset.provides.clone(),
                health,
            ),
        );
    }
    let mut apply = |records: &[poie_viability::engine::CreatedAsset]| {
        for record in records {
            let status = match record.status {
                poie_ontology::model::AssetStatus::Available => "available",
                poie_ontology::model::AssetStatus::Failed => "failed",
                poie_ontology::model::AssetStatus::Degraded => "degraded",
                poie_ontology::model::AssetStatus::Unknown => "unknown",
            };
            let entry = states
                .entry(record.id.clone())
                .or_insert_with(|| (record.kind.clone(), status.to_string(), record.provides.clone(), 1.0));
            entry.1 = status.to_string();
            if !record.provides.is_empty() {
                entry.2 = record.provides.clone();
            }
        }
    };
    apply(&native.created_assets);
    apply(&native.commissioned_assets);
    apply(&native.lifecycle_assets);
    apply(&native.scrapped_assets);
    let mut assets: Vec<AssetRecord> = states
        .into_iter()
        .map(|(id, (kind, status, provides, health))| AssetRecord {
            id,
            kind,
            status,
            provides,
            health: (health * 1_000_000.0) as u64,
        })
        .collect();
    assets.sort_by(|left, right| left.id.cmp(&right.id));
    let mut capabilities: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for asset in &assets {
        if asset.status != "available" {
            continue;
        }
        for capability in &asset.provides {
            capabilities.entry(capability.clone()).or_default().push(asset.id.clone());
        }
    }
    for providers in capabilities.values_mut() {
        providers.sort();
    }
    (assets, capabilities)
}

/// Lifespan observations that represent repairs: lifecycle records that became
/// Available and were neither freshly created, commissioned nor scrapped.
pub fn canonical_repaired_records(native: &poie_viability::engine::NativeEngineOutcome) -> Vec<RepairRecord> {
    let excluded: std::collections::BTreeSet<String> = native
        .created_assets
        .iter()
        .chain(&native.commissioned_assets)
        .chain(&native.scrapped_assets)
        .map(|record| record.id.clone())
        .collect();
    native
        .lifecycle_assets
        .iter()
        .filter(|record| {
            record.status == poie_ontology::model::AssetStatus::Available && !excluded.contains(&record.id)
        })
        .map(|record| RepairRecord { id: record.id.clone(), kind: record.kind.clone(), at_s: record.at_s })
        .collect()
}

/// Net capability change between two snapshots: provider count delta per
/// capability (positive = added executable capability providers).
pub fn capability_delta(before: &NativeSnapshot, after: &NativeSnapshot) -> BTreeMap<String, i64> {
    let mut capabilities: std::collections::BTreeSet<String> = before.capabilities.keys().cloned().collect();
    capabilities.extend(after.capabilities.keys().cloned());
    capabilities
        .into_iter()
        .map(|capability| {
            let left = before.capabilities.get(&capability).map(Vec::len).unwrap_or(0) as i64;
            let right = after.capabilities.get(&capability).map(Vec::len).unwrap_or(0) as i64;
            (capability, right - left)
        })
        .collect()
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
    if actual.assets.len() != reference.assets.len() {
        mismatches.push(Mismatch {
            field: "assets.len".into(),
            detail: format!("{} != {}", actual.assets.len(), reference.assets.len()),
        });
    }
    for (index, (left, right)) in actual.assets.iter().zip(&reference.assets).enumerate() {
        if left.id != right.id {
            mismatches.push(Mismatch {
                field: format!("assets[{index}].id"),
                detail: format!("{} != {}", left.id, right.id),
            });
        }
        if left.kind != right.kind {
            mismatches.push(Mismatch {
                field: format!("assets[{index}].kind"),
                detail: format!("{} != {}", left.kind, right.kind),
            });
        }
        if left.status != right.status {
            mismatches.push(Mismatch {
                field: format!("assets[{}].status", left.id),
                detail: format!("{} != {}", left.status, right.status),
            });
        }
        let mut left_provides = left.provides.clone();
        left_provides.sort();
        let mut right_provides = right.provides.clone();
        right_provides.sort();
        if left_provides != right_provides {
            mismatches.push(Mismatch {
                field: format!("assets[{}].provides", left.id),
                detail: format!("{left_provides:?} != {right_provides:?}"),
            });
        }
        if left.health != right.health {
            mismatches.push(Mismatch {
                field: format!("assets[{}].health", left.id),
                detail: format!("{} != {}", left.health as f64 / 1_000_000.0, right.health as f64 / 1_000_000.0),
            });
        }
    }
    if actual.capabilities != reference.capabilities {
        mismatches.push(Mismatch {
            field: "capabilities".into(),
            detail: format!("{:?} != {:?}", actual.capabilities, reference.capabilities),
        });
    }
    if actual.repaired.len() != reference.repaired.len() {
        mismatches.push(Mismatch {
            field: "repaired.len".into(),
            detail: format!("{} != {}", actual.repaired.len(), reference.repaired.len()),
        });
    }
    for (index, (left, right)) in actual.repaired.iter().zip(&reference.repaired).enumerate() {
        if left.id != right.id {
            mismatches.push(Mismatch {
                field: format!("repaired[{index}].id"),
                detail: format!("{} != {}", left.id, right.id),
            });
        }
        if left.kind != right.kind {
            mismatches.push(Mismatch {
                field: format!("repaired[{index}].kind"),
                detail: format!("{} != {}", left.kind, right.kind),
            });
        }
        if (left.at_s - right.at_s).abs() > 1e-9 {
            mismatches.push(Mismatch {
                field: format!("repaired[{index}].at_s"),
                detail: format!("{} != {}", left.at_s, right.at_s),
            });
        }
    }
    mismatches
}
