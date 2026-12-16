// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5 / Gate 8 slice: machine-checkable invariant certificates.
//!
//! Certificates carry the claimed bounds or weights; the verifier re-checks
//! initiation, consecution and threshold coverage independently from the
//! prover that produced them.

use crate::matrix_invariant::MatrixRecyclingSystem;
use crate::one_counter::{Guard, OneCounterSystem};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum InvariantCertificate {
    OneCounterLowerBounds { lower_bounds: Vec<i64> },
    MatrixWeights { weights: Vec<f64>, lambda: f64 },
}

pub fn verify_one_counter_certificate(system: &OneCounterSystem, lower_bounds: &[i64]) -> Result<(), String> {
    if lower_bounds.len() != system.states {
        return Err("lower_bound length mismatch".into());
    }
    if lower_bounds[system.initial_state] > system.initial_counter as i64 {
        return Err("initiation failed".into());
    }
    for transition in &system.transitions {
        let source = lower_bounds[transition.from];
        let weakest = match transition.guard {
            Guard::Always => source,
            Guard::Positive => source.max(1),
        };
        let expected = weakest + transition.delta;
        if expected < 0 {
            return Err(format!("transition {}->{} drives counter negative", transition.from, transition.to));
        }
        if lower_bounds[transition.to] > expected {
            return Err(format!("consecution failed on {}->{}", transition.from, transition.to));
        }
    }
    for bad in &system.bad {
        if (lower_bounds[bad.state] as u64) < bad.threshold {
            return Err(format!("bad state {} not excluded", bad.state));
        }
    }
    Ok(())
}

pub fn verify_matrix_certificate(system: &MatrixRecyclingSystem, weights: &[f64], lambda: f64) -> Result<(), String> {
    let dimension = system.initial.len();
    if weights.len() != dimension || system.matrix.len() != dimension || system.threshold.len() != dimension {
        return Err("dimension mismatch".into());
    }
    if lambda < 1.0 {
        return Err("lambda below 1".into());
    }
    if weights.iter().any(|weight| *weight <= 0.0) {
        return Err("weights must be strictly positive".into());
    }
    for row in 0..dimension {
        let next: f64 = (0..dimension).map(|column| system.matrix[row][column] * system.threshold[column]).sum();
        if next + 1e-9 < system.threshold[row] {
            return Err(format!("componentwise threshold closure failed at counter {row}"));
        }
    }
    if system.matrix.iter().flatten().any(|entry| *entry < 0.0) {
        return Err("negative matrix entry".into());
    }
    for index in 0..dimension {
        let transformed: f64 = (0..dimension).map(|row| system.matrix[row][index] * weights[row]).sum();
        if transformed + 1e-9 < lambda * weights[index] {
            return Err(format!("monotonicity failed at counter {index}"));
        }
    }
    if system.initial.iter().zip(&system.threshold).any(|(value, required)| value < required) {
        return Err("initial state below threshold".into());
    }
    let initial_weighted: f64 = weights.iter().zip(&system.initial).map(|(weight, value)| weight * value).sum();
    let required_weighted: f64 = weights.iter().zip(&system.threshold).map(|(weight, value)| weight * value).sum();
    if initial_weighted + 1e-9 < required_weighted {
        return Err("weighted initial value below required bound".into());
    }
    Ok(())
}

pub fn certificate_for(system: &OneCounterSystem) -> Option<InvariantCertificate> {
    match system.prove_safety() {
        crate::one_counter::SafetyResult::Proven { lower_bounds } => {
            Some(InvariantCertificate::OneCounterLowerBounds { lower_bounds })
        }
        _ => None,
    }
}

pub fn verify_certificate(system: &OneCounterSystem, certificate: &InvariantCertificate) -> Result<(), String> {
    match certificate {
        InvariantCertificate::OneCounterLowerBounds { lower_bounds } => {
            verify_one_counter_certificate(system, lower_bounds)
        }
        InvariantCertificate::MatrixWeights { .. } => Err("certificate type does not match one-counter system".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix_invariant::LinearInvariantResult;
    use crate::one_counter::{BadState, SafetyResult, Transition};

    fn system() -> OneCounterSystem {
        OneCounterSystem {
            states: 2,
            initial_state: 0,
            initial_counter: 2,
            transitions: vec![
                Transition { from: 0, to: 1, delta: -1, guard: Guard::Positive },
                Transition { from: 1, to: 0, delta: 2, guard: Guard::Always },
            ],
            bad: vec![BadState { state: 0, threshold: 1 }],
        }
    }

    #[test]
    fn valid_one_counter_certificate_verifies() {
        let system = system();
        let certificate = certificate_for(&system).expect("proven");
        assert_eq!(verify_certificate(&system, &certificate), Ok(()));
        assert!(matches!(system.prove_safety(), SafetyResult::Proven { .. }));
    }

    #[test]
    fn tampered_one_counter_certificate_is_rejected() {
        let system = system();
        assert!(verify_one_counter_certificate(&system, &[0, 0]).is_err());
        assert!(verify_one_counter_certificate(&system, &[2]).is_err());
    }

    #[test]
    fn matrix_certificate_verifies_and_tamper_fails() {
        let matrix_system = MatrixRecyclingSystem {
            matrix: vec![vec![1.0, 1.0], vec![1.0, 0.0]],
            initial: vec![2.0, 1.0],
            threshold: vec![1.0, 1.0],
            lambda: 1.0,
        };
        let weights = match matrix_system.prove() {
            LinearInvariantResult::Proven { weights, .. } => weights,
            other => panic!("expected proof, got {other:?}"),
        };
        assert_eq!(verify_matrix_certificate(&matrix_system, &weights, 1.0), Ok(()));
        assert!(verify_matrix_certificate(&matrix_system, &[0.0, 0.0], 1.0).is_err());
        assert!(verify_matrix_certificate(&matrix_system, &weights, 2.0).is_err());
    }
}
