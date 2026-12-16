// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 slice: audit a mid-run event timeline (health drops, asset failures,
//! quality changes) against task windows. Tasks may not start while a used asset
//! is degraded/failed or a used resource has the wrong quality, and a task that
//! spans an asset failure must be marked aborted.

use poie_ontology::model::LotQuality;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MidrunKind {
    HealthBelowMin { asset: String },
    AssetFailed { asset: String },
    QualityChanged { resource: String, quality: LotQuality },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MidrunEvent {
    pub at_s: f64,
    pub kind: MidrunKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaskWindow {
    pub task_id: String,
    pub start_s: f64,
    pub end_s: f64,
    pub assets: Vec<String>,
    pub resources: Vec<String>,
    pub aborted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MidrunReport {
    pub tasks: usize,
    pub aborted: usize,
    pub events: usize,
}

/// `required_quality` maps used resources to the quality the task requires.
pub fn audit_midrun(
    events: &[MidrunEvent],
    tasks: &[TaskWindow],
    required_quality: &BTreeMap<String, LotQuality>,
) -> Result<MidrunReport, String> {
    let mut previous = f64::NEG_INFINITY;
    for event in events {
        if !event.at_s.is_finite() {
            return Err("non-finite event time".into());
        }
        if event.at_s < previous - 1e-9 {
            return Err(format!("mid-run events out of order at {}", event.at_s));
        }
        previous = event.at_s;
    }
    let asset_blocked_at = |asset: &str, time: f64| -> bool {
        events.iter().any(|event| {
            event.at_s <= time + 1e-9
                && match &event.kind {
                    MidrunKind::HealthBelowMin { asset: target } => target == asset,
                    MidrunKind::AssetFailed { asset: target } => target == asset,
                    MidrunKind::QualityChanged { .. } => false,
                }
        })
    };
    let quality_at = |resource: &str, time: f64| -> Option<LotQuality> {
        events.iter().rev().filter(|event| event.at_s <= time + 1e-9).find_map(|event| match &event.kind {
            MidrunKind::QualityChanged { resource: target, quality } if target == resource => Some(*quality),
            _ => None,
        })
    };
    let mut aborted = 0usize;
    for task in tasks {
        if !task.start_s.is_finite() || !task.end_s.is_finite() || task.end_s < task.start_s {
            return Err(format!("task {} has invalid window", task.task_id));
        }
        for asset in &task.assets {
            if asset_blocked_at(asset, task.start_s) {
                return Err(format!("task {} starts while asset {} is degraded/failed", task.task_id, asset));
            }
        }
        for resource in &task.resources {
            if let Some(required) = required_quality.get(resource) {
                if let Some(actual) = quality_at(resource, task.start_s) {
                    if actual != *required {
                        return Err(format!(
                            "task {} starts with resource {} quality {:?}, requires {:?}",
                            task.task_id, resource, actual, required
                        ));
                    }
                }
            }
        }
        let failed_mid_task = events.iter().any(|event| {
            event.at_s > task.start_s + 1e-9
                && event.at_s < task.end_s - 1e-9
                && matches!(&event.kind, MidrunKind::AssetFailed { asset } if task.assets.contains(asset))
        });
        if failed_mid_task {
            if task.aborted {
                aborted += 1;
            } else {
                return Err(format!("task {} spans an asset failure but is not aborted", task.task_id));
            }
        }
    }
    Ok(MidrunReport { tasks: tasks.len(), aborted, events: events.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, start: f64, end: f64, assets: &[&str], aborted: bool) -> TaskWindow {
        TaskWindow {
            task_id: id.into(),
            start_s: start,
            end_s: end,
            assets: assets.iter().map(|asset| asset.to_string()).collect(),
            resources: vec!["ore".into()],
            aborted,
        }
    }

    #[test]
    fn clean_timeline_passes() {
        let events = vec![MidrunEvent { at_s: 10.0, kind: MidrunKind::HealthBelowMin { asset: "press-1".into() } }];
        let tasks = vec![task("t0", 0.0, 5.0, &["press-1"], false)];
        let report = audit_midrun(&events, &tasks, &BTreeMap::new()).expect("audit");
        assert_eq!(report.tasks, 1);
        assert_eq!(report.aborted, 0);
    }

    #[test]
    fn task_starting_after_degradation_is_rejected() {
        let events = vec![MidrunEvent { at_s: 10.0, kind: MidrunKind::HealthBelowMin { asset: "press-1".into() } }];
        let tasks = vec![task("t1", 10.0, 20.0, &["press-1"], false)];
        assert!(audit_midrun(&events, &tasks, &BTreeMap::new()).is_err());
    }

    #[test]
    fn task_spanning_failure_must_be_aborted() {
        let events = vec![MidrunEvent { at_s: 5.0, kind: MidrunKind::AssetFailed { asset: "press-1".into() } }];
        let running = vec![task("t0", 0.0, 10.0, &["press-1"], false)];
        assert!(audit_midrun(&events, &running, &BTreeMap::new()).is_err());
        let aborted = vec![task("t0", 0.0, 10.0, &["press-1"], true)];
        let report = audit_midrun(&events, &aborted, &BTreeMap::new()).expect("aborted task allowed");
        assert_eq!(report.aborted, 1);
    }

    #[test]
    fn quality_change_blocks_later_task_start() {
        let events = vec![MidrunEvent {
            at_s: 10.0,
            kind: MidrunKind::QualityChanged { resource: "ore".into(), quality: LotQuality::Rejected },
        }];
        let required = BTreeMap::from([("ore".to_string(), LotQuality::Accepted)]);
        let before = vec![task("t0", 0.0, 5.0, &[], false)];
        assert!(audit_midrun(&events, &before, &required).is_ok());
        let after = vec![task("t1", 12.0, 20.0, &[], false)];
        assert!(audit_midrun(&events, &after, &required).is_err());
        let out_of_order = vec![
            MidrunEvent {
                at_s: 10.0,
                kind: MidrunKind::QualityChanged { resource: "ore".into(), quality: LotQuality::Rejected },
            },
            MidrunEvent { at_s: 5.0, kind: MidrunKind::HealthBelowMin { asset: "press-1".into() } },
        ];
        assert!(audit_midrun(&out_of_order, &[], &required).is_err());
    }
}
