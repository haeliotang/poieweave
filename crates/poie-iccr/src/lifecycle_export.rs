// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 1 slice: derive a lifecycle event stream from a canonical native
//! execution outcome (created / commissioned / capability / failure / repair
//! observations). Scrap is not distinguishable from failure in the current
//! outcome structures and is intentionally not synthesized here.

use crate::lifecycle_audit::{LifecycleEvent, LifecycleEventKind};
use poie_ontology::model::{AssetStatus, Model};
use poie_viability::engine::NativeEngineOutcome;
use std::collections::{BTreeMap, BTreeSet};

/// Converts observed native outcome records into a chronological lifecycle
/// stream. Initial assets that only appear in lifecycle records are emitted as
/// created at t=0 (provenance for pre-existing equipment).
pub fn lifecycle_events_from_native(native: &NativeEngineOutcome) -> Vec<LifecycleEvent> {
    let mut events: Vec<LifecycleEvent> = Vec::new();
    let mut state: BTreeMap<String, &'static str> = BTreeMap::new();
    let mut failed_at: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut created_known: BTreeSet<String> = BTreeSet::new();

    let mut created = native.created_assets.clone();
    created.sort_by(|left, right| left.at_s.total_cmp(&right.at_s).then_with(|| left.id.cmp(&right.id)));
    for asset in created {
        events.push(LifecycleEvent {
            at_s: asset.at_s,
            asset: asset.id.clone(),
            kind: LifecycleEventKind::Created { parents: asset.parents.clone() },
        });
        created_known.insert(asset.id.clone());
        if asset.status == AssetStatus::Available {
            events.push(LifecycleEvent {
                at_s: asset.at_s,
                asset: asset.id.clone(),
                kind: LifecycleEventKind::Commissioned,
            });
            for capability in &asset.provides {
                events.push(LifecycleEvent {
                    at_s: asset.at_s,
                    asset: asset.id.clone(),
                    kind: LifecycleEventKind::CapabilityGained(capability.clone()),
                });
            }
            state.insert(asset.id.clone(), "available");
        } else {
            state.insert(asset.id.clone(), "unknown");
        }
    }

    let mut commissioned = native.commissioned_assets.clone();
    commissioned.sort_by(|left, right| left.at_s.total_cmp(&right.at_s).then_with(|| left.id.cmp(&right.id)));
    for asset in commissioned {
        if state.get(&asset.id).copied() == Some("available") {
            continue;
        }
        events.push(LifecycleEvent {
            at_s: asset.at_s,
            asset: asset.id.clone(),
            kind: LifecycleEventKind::Commissioned,
        });
        for capability in &asset.provides {
            events.push(LifecycleEvent {
                at_s: asset.at_s,
                asset: asset.id.clone(),
                kind: LifecycleEventKind::CapabilityGained(capability.clone()),
            });
        }
        state.insert(asset.id.clone(), "available");
    }

    let mut observed = native.lifecycle_assets.clone();
    observed.sort_by(|left, right| left.at_s.total_cmp(&right.at_s).then_with(|| left.id.cmp(&right.id)));
    for asset in observed {
        let current = state.get(&asset.id).copied();
        if !created_known.contains(&asset.id) && current.is_none() {
            events.push(LifecycleEvent {
                at_s: 0.0,
                asset: asset.id.clone(),
                kind: LifecycleEventKind::Created { parents: Vec::new() },
            });
            state.insert(asset.id.clone(), "available");
        }
        match asset.status {
            AssetStatus::Failed => {
                let already_failed = state.get(&asset.id).copied() == Some("failed");
                if !already_failed {
                    events.push(LifecycleEvent {
                        at_s: asset.at_s,
                        asset: asset.id.clone(),
                        kind: LifecycleEventKind::Failed,
                    });
                    state.insert(asset.id.clone(), "failed");
                    failed_at.entry(asset.id.clone()).or_default().push(asset.at_s);
                }
                let observed_scrap = native.scrapped_assets.iter().any(|scrapped| {
                    scrapped.id == asset.id && scrapped.kind == asset.kind && (scrapped.at_s - asset.at_s).abs() <= 1e-9
                });
                if observed_scrap {
                    events.push(LifecycleEvent {
                        at_s: asset.at_s,
                        asset: asset.id.clone(),
                        kind: LifecycleEventKind::Scrapped,
                    });
                    state.insert(asset.id.clone(), "scrapped");
                }
            }
            AssetStatus::Available => {
                if state.get(&asset.id).copied() == Some("failed") {
                    events.push(LifecycleEvent {
                        at_s: asset.at_s,
                        asset: asset.id.clone(),
                        kind: LifecycleEventKind::Repaired,
                    });
                    for capability in &asset.provides {
                        events.push(LifecycleEvent {
                            at_s: asset.at_s,
                            asset: asset.id.clone(),
                            kind: LifecycleEventKind::CapabilityGained(capability.clone()),
                        });
                    }
                    state.insert(asset.id.clone(), "available");
                }
            }
            _ => {}
        }
    }
    // Stable chronological order; equal timestamps keep emission order.
    events.sort_by(|left, right| left.at_s.total_cmp(&right.at_s));
    events
}

/// Compatibility wrapper: the native outcome now carries `scrapped_assets`, so
/// the outcome-only export can distinguish scrap from failure without model
/// metadata. The model argument is kept for existing callers.
pub fn lifecycle_events_with_scraps(native: &NativeEngineOutcome, _model: &Model) -> Vec<LifecycleEvent> {
    lifecycle_events_from_native(native)
}
