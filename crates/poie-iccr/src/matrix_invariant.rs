// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5 slice: parameterized linear invariants for an unbounded multi-counter
//! exchange subclass. A nonnegative transition matrix plus a nonnegative weight
//! vector with `A^T w >= lambda * w` yields a weighted sum that never decreases,
//! giving an inductive bound valid for arbitrarily many iterations.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatrixRecyclingSystem {
    /// Unbounded counter update matrix: `x' = A x`.
    pub matrix: Vec<Vec<f64>>,
    pub initial: Vec<f64>,
    /// Minimum required value for every counter.
    pub threshold: Vec<f64>,
    pub lambda: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LinearInvariantResult {
    Proven { weights: Vec<f64>, initial_weighted: f64, required_weighted: f64 },
    NotProven { reason: String },
}

fn dot(weights: &[f64], values: &[f64]) -> f64 {
    weights.iter().zip(values).map(|(weight, value)| weight * value).sum()
}

fn check_weight(system: &MatrixRecyclingSystem, weights: &[f64]) -> bool {
    let dimension = weights.len();
    if weights.iter().any(|weight| *weight <= 0.0) {
        return false;
    }
    // Coordinate-wise threshold closure: A * threshold >= threshold. This is
    // what makes the per-counter threshold claim sound; a weighted sum alone
    // does not imply every counter meets its threshold.
    for row in 0..dimension {
        let next: f64 = (0..dimension).map(|column| system.matrix[row][column] * system.threshold[column]).sum();
        if next + 1e-9 < system.threshold[row] {
            return false;
        }
    }
    for index in 0..dimension {
        // (A^T w)_i = sum_j A_{j,i} * w_j
        let transformed: f64 = (0..dimension).map(|row| system.matrix[row][index] * weights[row]).sum();
        if transformed + 1e-9 < system.lambda * weights[index] {
            return false;
        }
    }
    true
}

impl MatrixRecyclingSystem {
    pub fn prove(&self) -> LinearInvariantResult {
        let dimension = self.initial.len();
        if dimension == 0
            || self.matrix.len() != dimension
            || self.threshold.len() != dimension
            || self.matrix.iter().any(|row| row.len() != dimension)
        {
            return LinearInvariantResult::NotProven { reason: "dimension mismatch".into() };
        }
        if self.matrix.iter().flatten().any(|entry| *entry < 0.0) {
            return LinearInvariantResult::NotProven { reason: "negative matrix entry".into() };
        }
        if self.lambda < 1.0 {
            return LinearInvariantResult::NotProven { reason: "lambda below 1 cannot prove lower bounds".into() };
        }
        if self.initial.iter().zip(&self.threshold).any(|(value, required)| value < required) {
            return LinearInvariantResult::NotProven { reason: "initial state violates threshold".into() };
        }
        // Search nonnegative integer weights in a bounded template family.
        let max_weight = 4u32;
        let mut weights = vec![0u32; dimension];
        loop {
            let candidate: Vec<f64> = weights.iter().map(|value| *value as f64).collect();
            if candidate.iter().any(|value| *value > 0.0) && check_weight(self, &candidate) {
                let initial_weighted = dot(&candidate, &self.initial);
                let required_weighted = dot(&candidate, &self.threshold);
                if initial_weighted + 1e-9 >= required_weighted {
                    return LinearInvariantResult::Proven { weights: candidate, initial_weighted, required_weighted };
                }
            }
            // Increment odometer.
            let mut position = 0;
            loop {
                if position == dimension {
                    return LinearInvariantResult::NotProven { reason: "no monotone weight in template family".into() };
                }
                weights[position] += 1;
                if weights[position] <= max_weight {
                    break;
                }
                weights[position] = 0;
                position += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fibonacci_exchange_has_monotone_weight() {
        let system = MatrixRecyclingSystem {
            matrix: vec![vec![1.0, 1.0], vec![1.0, 0.0]],
            initial: vec![1.0, 1.0],
            threshold: vec![1.0, 0.0],
            lambda: 1.0,
        };
        match system.prove() {
            LinearInvariantResult::Proven { weights, .. } => {
                assert!(check_weight(&system, &weights));
                assert!(weights.iter().all(|weight| *weight >= 0.0));
            }
            other => panic!("expected proof, got {other:?}"),
        }
    }

    #[test]
    fn draining_matrix_is_not_proven() {
        let system = MatrixRecyclingSystem {
            matrix: vec![vec![0.0, 0.0], vec![1.0, 0.0]],
            initial: vec![1.0, 1.0],
            threshold: vec![1.0, 0.0],
            lambda: 1.0,
        };
        assert!(matches!(system.prove(), LinearInvariantResult::NotProven { .. }));
    }

    #[test]
    fn weighted_bound_holds_for_arbitrary_iterations() {
        let system = MatrixRecyclingSystem {
            matrix: vec![vec![1.0, 1.0], vec![1.0, 0.0]],
            initial: vec![2.0, 1.0],
            threshold: vec![1.0, 1.0],
            lambda: 1.0,
        };
        let weights = match system.prove() {
            LinearInvariantResult::Proven { weights, .. } => weights,
            other => panic!("expected proof, got {other:?}"),
        };
        let mut state = system.initial.clone();
        let required = dot(&weights, &system.threshold);
        for _ in 0..32 {
            let next: Vec<f64> = (0..2).map(|row| dot(&system.matrix[row], &state)).collect();
            state = next;
            assert!(dot(&weights, &state) + 1e-9 >= required);
        }
    }
}

#[cfg(test)]
mod soundness_tests {
    use super::*;

    #[test]
    fn weighted_sum_alone_does_not_cover_partial_threshold() {
        // Identity with a negative offset: weighted sum x2 can stay >= 1 while
        // x1 drains below its threshold, so the prover must reject it.
        let affine = AffineRecyclingSystem {
            matrix: vec![vec![1.0, 0.0], vec![0.0, 1.0]],
            offset: vec![-1.0, 0.0],
            initial: vec![2.0, 2.0],
            threshold: vec![1.0, 1.0],
            lambda: 1.0,
        };
        assert!(matches!(affine.prove(), AffineInvariantResult::NotProven { .. }));
        // Matrix subclass: A * threshold must dominate threshold componentwise.
        let matrix = MatrixRecyclingSystem {
            matrix: vec![vec![0.0, 0.0], vec![1.0, 0.0]],
            initial: vec![1.0, 1.0],
            threshold: vec![1.0, 0.0],
            lambda: 1.0,
        };
        assert!(matches!(matrix.prove(), LinearInvariantResult::NotProven { .. }));
    }
}

/// Affine multi-counter subclass: `x' = A x + b` with A nonnegative and a
/// constant offset b (positive = external inflow, negative = unavoidable drain).
/// A template weight with `A^T w >= lambda w` and `w·b >= 0` yields the same
/// inductive lower bound: `w·x_{t+1} >= lambda w·x_t + w·b >= lambda w·x_t`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AffineRecyclingSystem {
    pub matrix: Vec<Vec<f64>>,
    pub offset: Vec<f64>,
    pub initial: Vec<f64>,
    pub threshold: Vec<f64>,
    pub lambda: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AffineInvariantResult {
    Proven { weights: Vec<f64>, initial_weighted: f64, required_weighted: f64 },
    NotProven { reason: String },
}

fn affine_check_weight(system: &AffineRecyclingSystem, weights: &[f64]) -> bool {
    let dimension = weights.len();
    if weights.iter().any(|weight| *weight <= 0.0) {
        return false;
    }
    let offset_weighted = dot(weights, &system.offset);
    if offset_weighted < -1e-9 {
        return false;
    }
    // Coordinate-wise affine closure: A * threshold + offset >= threshold.
    for row in 0..dimension {
        let next: f64 = (0..dimension).map(|column| system.matrix[row][column] * system.threshold[column]).sum::<f64>()
            + system.offset[row];
        if next + 1e-9 < system.threshold[row] {
            return false;
        }
    }
    for index in 0..dimension {
        let transformed: f64 = (0..dimension).map(|row| system.matrix[row][index] * weights[row]).sum();
        if transformed + 1e-9 < system.lambda * weights[index] {
            return false;
        }
    }
    true
}

impl AffineRecyclingSystem {
    pub fn prove(&self) -> AffineInvariantResult {
        let dimension = self.initial.len();
        if dimension == 0
            || self.matrix.len() != dimension
            || self.offset.len() != dimension
            || self.threshold.len() != dimension
            || self.matrix.iter().any(|row| row.len() != dimension)
        {
            return AffineInvariantResult::NotProven { reason: "dimension mismatch".into() };
        }
        if self.matrix.iter().flatten().any(|entry| *entry < 0.0) {
            return AffineInvariantResult::NotProven { reason: "negative matrix entry".into() };
        }
        if self.lambda < 1.0 {
            return AffineInvariantResult::NotProven { reason: "lambda below 1".into() };
        }
        if self.initial.iter().zip(&self.threshold).any(|(value, required)| value < required) {
            return AffineInvariantResult::NotProven { reason: "initial state violates threshold".into() };
        }
        let max_weight = 4u32;
        let mut weights = vec![0u32; dimension];
        loop {
            let candidate: Vec<f64> = weights.iter().map(|value| *value as f64).collect();
            if candidate.iter().any(|value| *value > 0.0) && affine_check_weight(self, &candidate) {
                let initial_weighted = dot(&candidate, &self.initial);
                let required_weighted = dot(&candidate, &self.threshold);
                if initial_weighted + 1e-9 >= required_weighted {
                    return AffineInvariantResult::Proven { weights: candidate, initial_weighted, required_weighted };
                }
            }
            let mut position = 0;
            loop {
                if position == dimension {
                    return AffineInvariantResult::NotProven {
                        reason: "no affine monotone weight in template family".into(),
                    };
                }
                weights[position] += 1;
                if weights[position] <= max_weight {
                    break;
                }
                weights[position] = 0;
                position += 1;
            }
        }
    }
}

#[cfg(test)]
mod affine_tests {
    use super::*;

    #[test]
    fn positive_offset_affine_system_is_proven() {
        let system = AffineRecyclingSystem {
            matrix: vec![vec![1.0, 1.0], vec![1.0, 0.0]],
            offset: vec![1.0, 0.0],
            initial: vec![1.0, 1.0],
            threshold: vec![1.0, 1.0],
            lambda: 1.0,
        };
        match system.prove() {
            AffineInvariantResult::Proven { weights, .. } => assert!(affine_check_weight(&system, &weights)),
            other => panic!("expected proof, got {other:?}"),
        }
    }

    #[test]
    fn negative_offset_drain_is_not_proven() {
        let system = AffineRecyclingSystem {
            matrix: vec![vec![1.0, 0.0], vec![0.0, 1.0]],
            offset: vec![-1.0, 0.0],
            initial: vec![2.0, 2.0],
            threshold: vec![1.0, 1.0],
            lambda: 1.0,
        };
        assert!(matches!(system.prove(), AffineInvariantResult::NotProven { .. }));
    }

    #[test]
    fn affine_weighted_bound_holds_for_iterations() {
        let system = AffineRecyclingSystem {
            matrix: vec![vec![1.0, 1.0], vec![1.0, 0.0]],
            offset: vec![1.0, 1.0],
            initial: vec![2.0, 1.0],
            threshold: vec![1.0, 1.0],
            lambda: 1.0,
        };
        let weights = match system.prove() {
            AffineInvariantResult::Proven { weights, .. } => weights,
            other => panic!("expected proof, got {other:?}"),
        };
        let mut state = system.initial.clone();
        let required = dot(&weights, &system.threshold);
        for _ in 0..32 {
            let next: Vec<f64> = (0..2).map(|row| dot(&system.matrix[row], &state) + system.offset[row]).collect();
            state = next;
            assert!(dot(&weights, &state) + 1e-9 >= required);
        }
    }

    #[test]
    fn offset_cannot_rescue_insufficient_initial_threshold() {
        let system = AffineRecyclingSystem {
            matrix: vec![vec![1.0, 1.0], vec![1.0, 0.0]],
            offset: vec![10.0, 10.0],
            initial: vec![1.0, 0.5],
            threshold: vec![1.0, 1.0],
            lambda: 1.0,
        };
        assert!(matches!(system.prove(), AffineInvariantResult::NotProven { .. }));
    }
}
