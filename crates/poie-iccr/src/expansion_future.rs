// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: future reproduction potential pricing and dynamic execution
//! prices. A newly created asset's value includes discounted future output net
//! of maintenance under an exogenous price schedule.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FuturePotential {
    pub horizon_cycles: u32,
    pub base_price: f64,
    /// Per-cycle price growth rate (0.0 = static execution price).
    pub price_growth: f64,
    pub discount_rate: f64,
    pub output_per_cycle: f64,
    pub maintenance_per_cycle: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetPotential {
    Positive,
    Zero,
    Negative,
}

impl FuturePotential {
    pub fn net_present_value(&self) -> f64 {
        (0..self.horizon_cycles)
            .map(|cycle| {
                let cycle = cycle as f64;
                let price = self.base_price * (1.0 + self.price_growth).powf(cycle);
                let revenue = self.output_per_cycle * price;
                let net = revenue - self.maintenance_per_cycle;
                net / (1.0 + self.discount_rate).powf(cycle)
            })
            .sum()
    }

    pub fn classify(&self) -> NetPotential {
        let value = self.net_present_value();
        if value > 1e-9 {
            NetPotential::Positive
        } else if value < -1e-9 {
            NetPotential::Negative
        } else {
            NetPotential::Zero
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growing_price_turns_future_potential_positive() {
        let potential = FuturePotential {
            horizon_cycles: 10,
            base_price: 4.0,
            price_growth: 0.2,
            discount_rate: 0.05,
            output_per_cycle: 1.0,
            maintenance_per_cycle: 4.5,
        };
        assert_eq!(potential.classify(), NetPotential::Positive);
        assert!(potential.net_present_value() > 0.0);
    }

    #[test]
    fn static_price_under_high_maintenance_is_negative() {
        let potential = FuturePotential {
            horizon_cycles: 10,
            base_price: 4.0,
            price_growth: 0.0,
            discount_rate: 0.05,
            output_per_cycle: 1.0,
            maintenance_per_cycle: 4.5,
        };
        assert_eq!(potential.classify(), NetPotential::Negative);
        assert!(potential.net_present_value() < 0.0);
    }

    #[test]
    fn break_even_is_zero() {
        let potential = FuturePotential {
            horizon_cycles: 5,
            base_price: 5.0,
            price_growth: 0.0,
            discount_rate: 0.0,
            output_per_cycle: 1.0,
            maintenance_per_cycle: 5.0,
        };
        assert_eq!(potential.classify(), NetPotential::Zero);
        assert!(potential.net_present_value().abs() < 1e-9);
    }

    #[test]
    fn same_asset_flips_sign_with_price_schedule() {
        let static_price = FuturePotential {
            horizon_cycles: 10,
            base_price: 4.0,
            price_growth: 0.0,
            discount_rate: 0.05,
            output_per_cycle: 1.0,
            maintenance_per_cycle: 4.5,
        };
        let dynamic_price = FuturePotential { price_growth: 0.2, ..static_price.clone() };
        assert_eq!(static_price.classify(), NetPotential::Negative);
        assert_eq!(dynamic_price.classify(), NetPotential::Positive);
    }
}
