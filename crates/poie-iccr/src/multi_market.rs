// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: two coupled markets with own-price and cross-price demand
//! elasticity. Price updates follow damped excess demand; trajectories may
//! converge to an endogenous equilibrium or oscillate under excessive damping.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwoMarketParams {
    pub base_prices: [f64; 2],
    pub supply: [f64; 2],
    pub base_demand: [f64; 2],
    pub own_slope: [f64; 2],
    /// Positive cross slope: a higher price in the other market raises demand
    /// here (substitute goods).
    pub cross_slope: [f64; 2],
    pub damping: f64,
    pub min_price: f64,
    pub max_price: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwoMarketTrajectory {
    pub prices: Vec<[f64; 2]>,
    pub converged: bool,
    pub equilibrium: Option<[f64; 2]>,
}

impl TwoMarketParams {
    pub fn demand(&self, prices: [f64; 2]) -> [f64; 2] {
        let relative = |index: usize, price: f64| -> f64 {
            if self.base_prices[index].abs() < 1e-12 {
                0.0
            } else {
                (price - self.base_prices[index]) / self.base_prices[index]
            }
        };
        let mut demand = [0.0f64; 2];
        for index in 0..2 {
            let other = 1 - index;
            let own = relative(index, prices[index]);
            let cross = relative(other, prices[other]);
            demand[index] = (self.base_demand[index]
                * (1.0 - self.own_slope[index] * own + self.cross_slope[index] * cross))
                .max(0.0);
        }
        demand
    }

    fn next_prices(&self, prices: [f64; 2]) -> [f64; 2] {
        let demand = self.demand(prices);
        let mut next = [0.0f64; 2];
        for index in 0..2 {
            let excess = (demand[index] - self.supply[index]) / self.supply[index].max(1e-9);
            next[index] = (prices[index] * (1.0 + self.damping * excess)).clamp(self.min_price, self.max_price);
        }
        next
    }

    pub fn simulate(&self, steps: usize) -> TwoMarketTrajectory {
        let mut prices: Vec<[f64; 2]> = Vec::with_capacity(steps + 1);
        prices.push([
            self.base_prices[0].clamp(self.min_price, self.max_price),
            self.base_prices[1].clamp(self.min_price, self.max_price),
        ]);
        for _ in 0..steps {
            let next = self.next_prices(*prices.last().expect("price"));
            prices.push(next);
        }
        let converged = prices.len() >= 2
            && (0..2).all(|index| (prices[prices.len() - 1][index] - prices[prices.len() - 2][index]).abs() <= 1e-6);
        TwoMarketTrajectory { equilibrium: converged.then(|| *prices.last().expect("price")), prices, converged }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn balanced() -> TwoMarketParams {
        TwoMarketParams {
            base_prices: [10.0, 20.0],
            supply: [1.0, 1.0],
            base_demand: [1.0, 1.0],
            own_slope: [0.5, 0.5],
            cross_slope: [0.2, 0.2],
            damping: 0.2,
            min_price: 1.0,
            max_price: 200.0,
        }
    }

    #[test]
    fn balanced_two_market_stays_at_base_prices() {
        let trajectory = balanced().simulate(50);
        assert!(trajectory.converged);
        assert_eq!(trajectory.equilibrium, Some([10.0, 20.0]));
    }

    #[test]
    fn shortage_in_one_market_couples_to_second_market_equilibrium() {
        let market = TwoMarketParams {
            base_prices: [10.0, 10.0],
            supply: [1.0, 1.0],
            base_demand: [2.0, 1.0],
            own_slope: [0.5, 0.5],
            cross_slope: [0.2, 0.5],
            damping: 0.2,
            min_price: 1.0,
            max_price: 200.0,
        };
        let trajectory = market.simulate(800);
        assert!(trajectory.converged, "{:?}", trajectory.prices.last());
        let equilibrium = trajectory.equilibrium.expect("equilibrium");
        // Both markets settle above base; the shortage spills into market 2.
        assert!(equilibrium[0] > 10.0 && equilibrium[1] > 10.0, "{equilibrium:?}");
        let demand = market.demand(equilibrium);
        assert!((demand[0] - market.supply[0]).abs() < 0.02, "{demand:?}");
        assert!((demand[1] - market.supply[1]).abs() < 0.02, "{demand:?}");
    }

    #[test]
    fn excessive_damping_oscillates_in_two_markets() {
        let market = TwoMarketParams { base_demand: [2.0, 1.0], damping: 2.5, ..balanced() };
        let trajectory = market.simulate(80);
        assert!(!trajectory.converged);
        assert!(trajectory.equilibrium.is_none());
    }

    #[test]
    fn higher_cross_slope_raises_second_market_price_more() {
        let low_cross = TwoMarketParams { base_demand: [1.7, 1.0], ..balanced() };
        let high_cross = TwoMarketParams { base_demand: [1.7, 1.0], cross_slope: [0.2, 0.8], ..balanced() };
        let low = low_cross.simulate(800).equilibrium.expect("low equilibrium");
        let high = high_cross.simulate(800).equilibrium.expect("high equilibrium");
        assert!(high[1] > low[1], "low {low:?} high {high:?}");
    }
}
