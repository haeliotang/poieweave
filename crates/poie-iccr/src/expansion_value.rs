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
    fn external_price_change_is_reflected_in_material_cost() {
        let base = input(3.0, 1, 0.0);
        let dependencies = vec![ExternalDependencyPrice {
            name: "catalyst".into(),
            units_per_build: 2.0,
            base_unit_price: 1.0,
            build_time_multiplier: 1.0,
        }];
        let (valuation, impact) = value_expansion_with_prices(&base, &dependencies);
        assert!((impact.base_dependency_cost - 2.0).abs() < 1e-9);
        assert!((impact.changed_dependency_cost - 2.0).abs() < 1e-9);
        assert!(valuation.net_gain > 0.0);
    }

    #[test]
    fn price_spike_flips_positive_expansion_negative() {
        let base = input(3.0, 1, 0.0);
        let dependencies = vec![ExternalDependencyPrice {
            name: "catalyst".into(),
            units_per_build: 2.0,
            base_unit_price: 1.0,
            build_time_multiplier: 9.0,
        }];
        let (valuation, impact) = value_expansion_with_prices(&base, &dependencies);
        assert!((impact.changed_dependency_cost - 18.0).abs() < 1e-9);
        assert!(impact.net_gain_delta < 0.0);
        assert!(valuation.net_gain < 0.0, "{}", valuation.net_gain);
    }

    #[test]
    fn price_drop_improves_net_gain() {
        let base = input(3.0, 1, 0.0);
        let dependencies = vec![ExternalDependencyPrice {
            name: "catalyst".into(),
            units_per_build: 2.0,
            base_unit_price: 2.0,
            build_time_multiplier: 0.25,
        }];
        let (_, impact) = value_expansion_with_prices(&base, &dependencies);
        assert!(impact.net_gain_delta > 0.0);
        assert!((impact.changed_dependency_cost - 1.0).abs() < 1e-9);
    }

    #[test]
    fn negative_expansion_is_reported() {
        let value = value_expansion(&input(1.05, 3, 2.0));
        assert!(value.opportunity_cost > 0.0);
        assert!(value.net_gain < 0.0, "{}", value.net_gain);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExternalDependencyPrice {
    pub name: String,
    pub units_per_build: f64,
    pub base_unit_price: f64,
    /// Price multiplier applied at build time (1.0 = unchanged).
    pub build_time_multiplier: f64,
}

impl ExternalDependencyPrice {
    pub fn base_cost(&self) -> f64 {
        self.units_per_build * self.base_unit_price
    }

    pub fn changed_cost(&self) -> f64 {
        self.base_cost() * self.build_time_multiplier
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PriceImpact {
    pub base_dependency_cost: f64,
    pub changed_dependency_cost: f64,
    pub base_net_gain: f64,
    pub changed_net_gain: f64,
    pub net_gain_delta: f64,
}

/// Re-value an expansion when external dependency prices change at build time.
/// The valuation shares the same horizon and baseline arm; only the build
/// material cost and reported net gain change.
pub fn value_expansion_with_prices(
    input: &ExpansionInput,
    dependencies: &[ExternalDependencyPrice],
) -> (ExpansionValuation, PriceImpact) {
    let base_dependency_cost: f64 = dependencies.iter().map(ExternalDependencyPrice::base_cost).sum();
    let changed_dependency_cost: f64 = dependencies.iter().map(ExternalDependencyPrice::changed_cost).sum();
    let mut base_input = input.clone();
    base_input.build_material_cost += base_dependency_cost;
    let mut changed_input = input.clone();
    changed_input.build_material_cost += changed_dependency_cost;
    let base = value_expansion(&base_input);
    let changed = value_expansion(&changed_input);
    let impact = PriceImpact {
        base_dependency_cost,
        changed_dependency_cost,
        base_net_gain: base.net_gain,
        changed_net_gain: changed.net_gain,
        net_gain_delta: changed.net_gain - base.net_gain,
    };
    (changed, impact)
}
