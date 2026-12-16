// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: endogenous price feedback in a small producer/consumer market.
//! Price updates from excess demand with a damped step; trajectories may
//! converge to an equilibrium, hit a price bound, or oscillate.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarketParams {
    pub base_price: f64,
    pub supply: f64,
    pub base_demand: f64,
    /// Demand falls as price rises above base: demand = base_demand * (1 - slope*(p-base)/base).
    pub demand_slope: f64,
    pub damping: f64,
    pub min_price: f64,
    pub max_price: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarketTrajectory {
    pub prices: Vec<f64>,
    pub converged: bool,
    pub equilibrium: Option<f64>,
}

impl MarketParams {
    pub fn demand(&self, price: f64) -> f64 {
        let relative = if self.base_price.abs() < 1e-12 { 0.0 } else { (price - self.base_price) / self.base_price };
        (self.base_demand * (1.0 - self.demand_slope * relative)).max(0.0)
    }

    fn next_price(&self, price: f64) -> f64 {
        let excess = (self.demand(price) - self.supply) / self.supply.max(1e-9);
        let updated = price * (1.0 + self.damping * excess);
        updated.clamp(self.min_price, self.max_price)
    }

    pub fn simulate(&self, steps: usize) -> MarketTrajectory {
        let mut prices = Vec::with_capacity(steps + 1);
        prices.push(self.base_price.clamp(self.min_price, self.max_price));
        for _ in 0..steps {
            let next = self.next_price(*prices.last().expect("price"));
            prices.push(next);
        }
        let last = *prices.last().expect("price");
        let converged = prices.len() >= 2 && (prices[prices.len() - 1] - prices[prices.len() - 2]).abs() <= 1e-6;
        MarketTrajectory { prices, converged, equilibrium: converged.then_some(last) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_market_keeps_base_price() {
        let market = MarketParams {
            base_price: 10.0,
            supply: 1.0,
            base_demand: 1.0,
            demand_slope: 0.5,
            damping: 0.2,
            min_price: 1.0,
            max_price: 100.0,
        };
        let trajectory = market.simulate(50);
        assert!(trajectory.converged);
        assert!((trajectory.equilibrium.expect("eq") - 10.0).abs() < 1e-6);
    }

    #[test]
    fn shortage_raises_price_to_endogenous_equilibrium() {
        // demand = 2*(1 - 0.5*(p-10)/10); supply = 1 -> demand = 1 at p = 20.
        let market = MarketParams {
            base_price: 10.0,
            supply: 1.0,
            base_demand: 2.0,
            demand_slope: 0.5,
            damping: 0.2,
            min_price: 1.0,
            max_price: 100.0,
        };
        let trajectory = market.simulate(400);
        assert!(trajectory.converged, "{:?}", trajectory.prices.last());
        let equilibrium = trajectory.equilibrium.expect("eq");
        assert!((equilibrium - 20.0).abs() < 0.05, "{equilibrium}");
        assert!(*trajectory.prices.last().expect("last") > market.base_price);
    }

    #[test]
    fn surplus_falls_to_price_floor() {
        let market = MarketParams {
            base_price: 10.0,
            supply: 1.0,
            base_demand: 0.8,
            demand_slope: 0.2,
            damping: 0.3,
            min_price: 5.0,
            max_price: 100.0,
        };
        let trajectory = market.simulate(200);
        assert!(trajectory.converged);
        assert!((trajectory.prices.last().expect("last") - 5.0).abs() < 1e-6);
    }

    #[test]
    fn excessive_damping_oscillates_without_convergence() {
        let market = MarketParams {
            base_price: 10.0,
            supply: 1.0,
            base_demand: 2.0,
            demand_slope: 0.5,
            damping: 2.5,
            min_price: 1.0,
            max_price: 100.0,
        };
        let trajectory = market.simulate(80);
        assert!(!trajectory.converged, "excessive damping should not converge: {:?}", &trajectory.prices[..10]);
        assert!(trajectory.equilibrium.is_none());
    }
}
