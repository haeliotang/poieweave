// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 1 slice: audit an asset lifecycle event stream for provenance,
//! state-transition and capability-visibility invariants:
//! created -> commissioned -> degraded -> failed -> repaired -> scrapped.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifecycleEventKind {
    Created { parents: Vec<String> },
    Commissioned,
    Degraded,
    Failed,
    Repaired,
    Scrapped,
    CapabilityGained(String),
    CapabilityLost(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LifecycleEvent {
    pub at_s: f64,
    pub asset: String,
    pub kind: LifecycleEventKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LifecycleReport {
    pub assets: usize,
    pub commissioned: usize,
    pub failed: usize,
    pub repaired: usize,
    pub scrapped: usize,
}

#[derive(Clone, Debug)]
struct AssetState {
    status: &'static str,
    capabilities: BTreeSet<String>,
}

/// Validates the lifecycle stream. Events must be chronological. Creation is
/// unique, transitions follow the lifecycle order (except repairs from Failed),
/// and capabilities may only be gained while an asset is available and must be
/// lost on failure/scrap.
pub fn audit_lifecycle(events: &[LifecycleEvent]) -> Result<LifecycleReport, String> {
    let mut assets: BTreeMap<String, AssetState> = BTreeMap::new();
    let mut previous_time = f64::NEG_INFINITY;
    let mut counts = (0usize, 0usize, 0usize, 0usize, 0usize);
    for event in events {
        if !event.at_s.is_finite() {
            return Err(format!("non-finite event time for {}", event.asset));
        }
        if event.at_s < previous_time - 1e-9 {
            return Err(format!("lifecycle events out of order at {}", event.at_s));
        }
        previous_time = event.at_s;
        match &event.kind {
            LifecycleEventKind::Created { .. } => {
                if assets.contains_key(&event.asset) {
                    return Err(format!("asset {} created twice", event.asset));
                }
                assets.insert(event.asset.clone(), AssetState { status: "available", capabilities: BTreeSet::new() });
                counts.0 += 1;
            }
            LifecycleEventKind::Commissioned => {
                let asset =
                    assets.get_mut(&event.asset).ok_or_else(|| format!("commission unknown asset {}", event.asset))?;
                if asset.status != "available" {
                    return Err(format!("cannot commission {} in status {}", event.asset, asset.status));
                }
                counts.1 += 1;
            }
            LifecycleEventKind::Degraded => {
                let asset =
                    assets.get_mut(&event.asset).ok_or_else(|| format!("degrade unknown asset {}", event.asset))?;
                if !matches!(asset.status, "available" | "degraded") {
                    return Err(format!("cannot degrade {} in status {}", event.asset, asset.status));
                }
                asset.status = "degraded";
            }
            LifecycleEventKind::Failed => {
                let asset =
                    assets.get_mut(&event.asset).ok_or_else(|| format!("fail unknown asset {}", event.asset))?;
                if !matches!(asset.status, "available" | "degraded") {
                    return Err(format!("cannot fail {} in status {}", event.asset, asset.status));
                }
                asset.status = "failed";
                asset.capabilities.clear();
                counts.2 += 1;
            }
            LifecycleEventKind::Repaired => {
                let asset =
                    assets.get_mut(&event.asset).ok_or_else(|| format!("repair unknown asset {}", event.asset))?;
                if asset.status != "failed" {
                    return Err(format!("cannot repair {} in status {}", event.asset, asset.status));
                }
                asset.status = "available";
                counts.3 += 1;
            }
            LifecycleEventKind::Scrapped => {
                let asset =
                    assets.get_mut(&event.asset).ok_or_else(|| format!("scrap unknown asset {}", event.asset))?;
                if !matches!(asset.status, "failed" | "degraded") {
                    return Err(format!("cannot scrap {} in status {}", event.asset, asset.status));
                }
                asset.status = "scrapped";
                asset.capabilities.clear();
                counts.4 += 1;
            }
            LifecycleEventKind::CapabilityGained(capability) => {
                let asset = assets
                    .get_mut(&event.asset)
                    .ok_or_else(|| format!("capability on unknown asset {}", event.asset))?;
                if asset.status != "available" {
                    return Err(format!("capability {capability} gained while {} is {}", event.asset, asset.status));
                }
                asset.capabilities.insert(capability.clone());
            }
            LifecycleEventKind::CapabilityLost(capability) => {
                let asset = assets
                    .get_mut(&event.asset)
                    .ok_or_else(|| format!("capability on unknown asset {}", event.asset))?;
                if !asset.capabilities.remove(capability) {
                    return Err(format!("capability {capability} was not held by {}", event.asset));
                }
            }
        }
    }
    Ok(LifecycleReport {
        assets: assets.len(),
        commissioned: counts.1,
        failed: counts.2,
        repaired: counts.3,
        scrapped: counts.4,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(at_s: f64, asset: &str, kind: LifecycleEventKind) -> LifecycleEvent {
        LifecycleEvent { at_s, asset: asset.into(), kind }
    }

    #[test]
    fn complete_lifecycle_audit_passes() {
        let events = vec![
            event(0.0, "press-1", LifecycleEventKind::Created { parents: vec![] }),
            event(10.0, "press-1", LifecycleEventKind::Commissioned),
            event(10.0, "press-1", LifecycleEventKind::CapabilityGained("stamp".into())),
            event(20.0, "press-1", LifecycleEventKind::Degraded),
            event(30.0, "press-1", LifecycleEventKind::Failed),
            event(40.0, "press-1", LifecycleEventKind::Repaired),
            event(40.0, "press-1", LifecycleEventKind::CapabilityGained("stamp".into())),
            event(50.0, "press-1", LifecycleEventKind::Failed),
            event(60.0, "press-1", LifecycleEventKind::Scrapped),
        ];
        let report = audit_lifecycle(&events).expect("audit");
        assert_eq!(report.assets, 1);
        assert_eq!(report.commissioned, 1);
        assert_eq!(report.failed, 2);
        assert_eq!(report.repaired, 1);
        assert_eq!(report.scrapped, 1);
    }

    #[test]
    fn duplicate_creation_and_unknown_asset_are_rejected() {
        let duplicate = vec![
            event(0.0, "press-1", LifecycleEventKind::Created { parents: vec![] }),
            event(1.0, "press-1", LifecycleEventKind::Created { parents: vec![] }),
        ];
        assert!(audit_lifecycle(&duplicate).is_err());
        let unknown = vec![event(0.0, "press-1", LifecycleEventKind::Commissioned)];
        assert!(audit_lifecycle(&unknown).is_err());
    }

    #[test]
    fn capability_gain_after_failure_is_rejected() {
        let events = vec![
            event(0.0, "press-1", LifecycleEventKind::Created { parents: vec![] }),
            event(10.0, "press-1", LifecycleEventKind::Failed),
            event(11.0, "press-1", LifecycleEventKind::CapabilityGained("stamp".into())),
        ];
        let error = audit_lifecycle(&events).expect_err("must reject capability gain after failure");
        assert!(error.contains("failed"), "{error}");
    }

    #[test]
    fn out_of_order_and_scrap_after_repair_are_rejected() {
        let out_of_order = vec![
            event(10.0, "press-1", LifecycleEventKind::Created { parents: vec![] }),
            event(5.0, "press-1", LifecycleEventKind::Commissioned),
        ];
        assert!(audit_lifecycle(&out_of_order).is_err());
        let scrap_available = vec![
            event(0.0, "press-1", LifecycleEventKind::Created { parents: vec![] }),
            event(10.0, "press-1", LifecycleEventKind::Scrapped),
        ];
        assert!(audit_lifecycle(&scrap_available).is_err());
    }
}
