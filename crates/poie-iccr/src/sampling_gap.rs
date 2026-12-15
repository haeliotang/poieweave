// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 slice: reproduce the gap between step-boundary health checks and
//! continuous (sub-step) health sampling. Wear is modeled linearly over a
//! process duration; the canonical engine currently checks at step boundaries.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WearStep {
    pub start_s: f64,
    pub duration_s: f64,
    pub health_before: f64,
    /// Wear applied by the process (linear over the step, or lumped at end).
    pub wear_per_use: f64,
    pub min_health: f64,
}

impl WearStep {
    pub fn end_s(&self) -> f64 {
        self.start_s + self.duration_s
    }

    /// Current engine behavior: health is only checked before the step starts.
    pub fn boundary_only_allows(&self) -> bool {
        self.health_before >= self.min_health
    }

    /// Continuous sampling: reject if health falls below `min_health` at any
    /// point during the step under linear wear.
    pub fn continuous_allows(&self) -> bool {
        self.first_violation_s().is_none()
    }

    /// Time at which health first drops below `min_health` under linear wear.
    pub fn first_violation_s(&self) -> Option<f64> {
        if self.health_before < self.min_health {
            return Some(self.start_s);
        }
        if self.wear_per_use <= 0.0 || self.duration_s <= 0.0 {
            return None;
        }
        let final_health = self.health_before - self.wear_per_use;
        if final_health >= self.min_health - 1e-12 {
            return None;
        }
        let fraction = (self.health_before - self.min_health) / self.wear_per_use;
        Some(self.start_s + fraction * self.duration_s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_only_misses_mid_step_crossing() {
        let step = WearStep { start_s: 0.0, duration_s: 10.0, health_before: 0.9, wear_per_use: 0.8, min_health: 0.2 };
        assert!(step.boundary_only_allows(), "boundary check accepts the step");
        assert!(!step.continuous_allows(), "continuous sampling must reject the step");
        let violation = step.first_violation_s().expect("violation");
        assert!((violation - 8.75).abs() < 1e-9, "{violation}");
        assert!(violation < step.end_s());
    }

    #[test]
    fn safe_step_is_allowed_by_both() {
        let step = WearStep { start_s: 0.0, duration_s: 10.0, health_before: 0.9, wear_per_use: 0.2, min_health: 0.2 };
        assert!(step.boundary_only_allows());
        assert!(step.continuous_allows());
        assert!(step.first_violation_s().is_none());
    }

    #[test]
    fn step_starting_degraded_is_rejected_by_both() {
        let step = WearStep { start_s: 5.0, duration_s: 10.0, health_before: 0.1, wear_per_use: 0.0, min_health: 0.2 };
        assert!(!step.boundary_only_allows());
        assert!(!step.continuous_allows());
        assert_eq!(step.first_violation_s(), Some(5.0));
    }
}
