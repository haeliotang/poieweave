// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: opportunity-cost-aware expansion valuation under a shared
//! horizon and identical initial conditions.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpansionInput {
    /// Baseline output per step with no expansion.
    pub baseline_rate_per_step: f64,
    /// Output produced during the build window (often zero while capacity is
    /// converted to construction).
    pub expanded_rate_during_build: f64,
    /// Steps spent building.
    pub build_steps: u32,
    /// Output per step after construction completes.
    pub expanded_rate_after: f64,
    /// Shared comparison horizon in steps.
    pub horizon_steps: u32,
    /// One-time material cost expressed in output-equivalent units.
    pub build_material_cost: f64,
    /// Maintenance cost per post-build step in output-equivalent units.
    pub maintenance_per_step_after: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpansionValuation {
    pub baseline_output: f64,
    pub expanded_output: f64,
    pub opportunity_cost: f64,
    pub material_cost: f64,
    pub maintenance_cost: f64,
    pub net_gain: f64,
}

pub fn value_expansion(input: &ExpansionInput) -> ExpansionValuation {
    let horizon = input.horizon_steps as f64;
    let build = (input.build_steps as f64).min(horizon);
    let after = (horizon - build).max(0.0);
    let baseline_output = input.baseline_rate_per_step * horizon;
    let expanded_output = input.expanded_rate_during_build * build + input.expanded_rate_after * after;
    let opportunity_cost = (input.baseline_rate_per_step - input.expanded_rate_during_build) * build;
    let material_cost = input.build_material_cost;
    let maintenance_cost = input.maintenance_per_step_after * after;
    let net_gain = expanded_output - baseline_output - material_cost - maintenance_cost;
    ExpansionValuation { baseline_output, expanded_output, opportunity_cost, material_cost, maintenance_cost, net_gain }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(rate_after: f64, build_steps: u32, material: f64) -> ExpansionInput {
        ExpansionInput {
            baseline_rate_per_step: 1.0,
            expanded_rate_during_build: 0.0,
            build_steps,
            expanded_rate_after: rate_after,
            horizon_steps: 10,
            build_material_cost: material,
            maintenance_per_step_after: 0.0,
        }
    }

    #[test]
    fn positive_expansion_net_gain_accounts_for_opportunity_cost() {
        let value = value_expansion(&input(3.0, 1, 0.5));
        assert!((value.baseline_output - 10.0).abs() < 1e-9);
        assert!((value.expanded_output - 27.0).abs() < 1e-9);
        assert!((value.opportunity_cost - 1.0).abs() < 1e-9);
        assert!(value.net_gain > 0.0);
    }

    #[test]
    fn zero_net_gain_is_reproducible() {
        // baseline 10; expanded 2*3 = 6 + build loss; choose material to zero.
        let value = value_expansion(&input(1.5, 2, 0.0));
        assert!((value.expanded_output - 12.0).abs() < 1e-9);
        assert!((value.net_gain - 2.0).abs() < 1e-9);
        let mut neutral = input(1.5, 2, 2.0);
        neutral.maintenance_per_step_after = 0.0;
        let value = value_expansion(&neutral);
        assert!((value.net_gain).abs() < 1e-9);
    }

    #[test]
    fn negative_expansion_is_reported() {
        let value = value_expansion(&input(1.05, 3, 2.0));
        assert!(value.opportunity_cost > 0.0);
        assert!(value.net_gain < 0.0, "{}", value.net_gain);
    }
}
