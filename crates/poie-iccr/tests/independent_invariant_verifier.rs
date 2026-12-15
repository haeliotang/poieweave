// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::invariant_certificate::{certificate_for, InvariantCertificate};
use poie_iccr::matrix_invariant::{LinearInvariantResult, MatrixRecyclingSystem};
use poie_iccr::one_counter::{BadState, Guard, OneCounterSystem, Transition};
use serde_json::json;
use std::process::Command;

fn verify_with_python(payload: &serde_json::Value) -> bool {
    let path = std::env::temp_dir().join(format!("iccr2-independent-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::to_vec(payload).expect("json")).expect("write");
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/phase70/independent_verifier.py");
    let output = Command::new("python3").arg(script).arg(&path).output().expect("python3");
    let _ = std::fs::remove_file(&path);
    output.status.success()
}

#[test]
fn independent_python_verifier_accepts_valid_and_rejects_tampered_certificates() {
    let system = OneCounterSystem {
        states: 2,
        initial_state: 0,
        initial_counter: 2,
        transitions: vec![
            Transition { from: 0, to: 1, delta: -1, guard: Guard::Positive },
            Transition { from: 1, to: 0, delta: 2, guard: Guard::Always },
        ],
        bad: vec![BadState { state: 0, threshold: 1 }],
    };
    let certificate = certificate_for(&system).expect("certificate");
    let payload = json!({
        "kind": "one_counter",
        "system": serde_json::to_value(&system).expect("system"),
        "certificate": serde_json::to_value(&certificate).expect("certificate"),
    });
    assert!(verify_with_python(&payload), "valid one-counter certificate must verify independently");
    let mut tampered = payload.clone();
    if let InvariantCertificate::OneCounterLowerBounds { .. } = certificate {
        tampered["certificate"] =
            serde_json::to_value(InvariantCertificate::OneCounterLowerBounds { lower_bounds: vec![0, 0] })
                .expect("tampered");
    }
    assert!(!verify_with_python(&tampered), "tampered bounds must be rejected");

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
    let matrix_payload = json!({
        "kind": "matrix",
        "system": serde_json::to_value(&matrix_system).expect("system"),
        "certificate": serde_json::to_value(InvariantCertificate::MatrixWeights { weights, lambda: 1.0 }).expect("certificate"),
    });
    assert!(verify_with_python(&matrix_payload), "valid matrix certificate must verify independently");
    let mut vacuous = matrix_payload.clone();
    vacuous["certificate"] =
        serde_json::to_value(InvariantCertificate::MatrixWeights { weights: vec![0.0, 0.0], lambda: 1.0 })
            .expect("vacuous");
    assert!(!verify_with_python(&vacuous), "vacuous matrix weights must be rejected");
}
