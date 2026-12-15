// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 slice: audit recorded asset-health samples from a canonical execution
//! trace for ordering, range and degradation invariants.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HealthAudit {
    pub asset: String,
    pub min_health: f64,
    pub samples: Vec<(f64, f64)>,
    pub below_min_samples: usize,
}

/// Checks that samples are time-ordered, within [0, 1], and consistent with a
/// wear-only asset (non-increasing health). Returns the audit report; use
/// `below_min_samples` to see when the asset crossed its usability floor.
pub fn audit_health_samples(asset: &str, min_health: f64, samples: &[(f64, f64)]) -> Result<HealthAudit, String> {
    if !(0.0..=1.0).contains(&min_health) {
        return Err("min_health outside [0,1]".into());
    }
    let mut previous_time = f64::NEG_INFINITY;
    let mut previous_health = f64::INFINITY;
    let mut below_min_samples = 0usize;
    for (time, health) in samples {
        if !time.is_finite() || !health.is_finite() {
            return Err("non-finite health sample".into());
        }
        if *time < previous_time - 1e-9 {
            return Err(format!("health samples out of order at {time}"));
        }
        if !(0.0..=1.0).contains(health) {
            return Err(format!("health {health} outside [0,1]"));
        }
        if *health > previous_health + 1e-9 {
            return Err(format!("health increased without repair at {time}"));
        }
        if *health < min_health {
            below_min_samples += 1;
        }
        previous_time = *time;
        previous_health = *health;
    }
    Ok(HealthAudit { asset: asset.into(), min_health, samples: samples.to_vec(), below_min_samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_degradation_audit_passes() {
        let report = audit_health_samples("press", 0.2, &[(10.0, 0.5), (20.0, 0.1)]).expect("audit");
        assert_eq!(report.below_min_samples, 1);
        assert_eq!(report.samples.len(), 2);
    }

    #[test]
    fn invalid_samples_are_rejected() {
        assert!(audit_health_samples("press", 0.2, &[(20.0, 0.5), (10.0, 0.4)]).is_err());
        assert!(audit_health_samples("press", 0.2, &[(10.0, 0.5), (20.0, 0.6)]).is_err());
        assert!(audit_health_samples("press", 0.2, &[(10.0, 1.5)]).is_err());
    }
}
