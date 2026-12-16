// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::invariant_certificate::{verify_matrix_certificate, InvariantCertificate};
use poie_iccr::matrix_invariant::{LinearInvariantResult, MatrixRecyclingSystem};
use std::process::Command;

fn run_python_prover(system: &MatrixRecyclingSystem) -> serde_json::Value {
    let path = std::env::temp_dir().join(format!("iccr2-matrix-prover-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::to_vec(system).expect("json")).expect("write");
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/phase84/independent_matrix_prover.py");
    let output = Command::new("python3").arg(script).arg(&path).output().expect("python3");
    let _ = std::fs::remove_file(&path);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("prover json")
}

#[test]
fn independent_python_matrix_prover_certificate_verifies_in_rust() {
    let fibonacci = MatrixRecyclingSystem {
        matrix: vec![vec![1.0, 1.0], vec![1.0, 0.0]],
        initial: vec![2.0, 1.0],
        threshold: vec![1.0, 1.0],
        lambda: 1.0,
    };
    let result = run_python_prover(&fibonacci);
    assert_eq!(result["proven"], true, "{result}");
    let certificate: InvariantCertificate = serde_json::from_value(result["certificate"].clone()).expect("certificate");
    let InvariantCertificate::MatrixWeights { weights, lambda } = certificate else {
        panic!("unexpected certificate kind");
    };
    verify_matrix_certificate(&fibonacci, &weights, lambda).expect("Rust verifier accepts Python matrix certificate");
    assert!(matches!(fibonacci.prove(), LinearInvariantResult::Proven { .. }));

    let draining = MatrixRecyclingSystem {
        matrix: vec![vec![0.0, 0.0], vec![1.0, 0.0]],
        initial: vec![1.0, 1.0],
        threshold: vec![1.0, 0.0],
        lambda: 1.0,
    };
    let rejected = run_python_prover(&draining);
    assert_eq!(rejected["proven"], false, "{rejected}");
    assert!(matches!(draining.prove(), LinearInvariantResult::NotProven { .. }));
}
