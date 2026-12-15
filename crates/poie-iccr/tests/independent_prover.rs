// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::invariant_certificate::{verify_one_counter_certificate, InvariantCertificate};
use poie_iccr::one_counter::{BadState, Guard, OneCounterSystem, Transition};
use std::process::Command;

fn run_python_prover(system: &OneCounterSystem) -> serde_json::Value {
    let path = std::env::temp_dir().join(format!("iccr2-prover-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::to_vec(system).expect("json")).expect("write");
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../audit/iccr2/phase82/independent_prover.py");
    let output = Command::new("python3").arg(script).arg(&path).output().expect("python3");
    let _ = std::fs::remove_file(&path);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("prover json")
}

#[test]
fn independent_python_prover_certificate_verifies_in_rust() {
    let safe = OneCounterSystem {
        states: 2,
        initial_state: 0,
        initial_counter: 2,
        transitions: vec![
            Transition { from: 0, to: 1, delta: -1, guard: Guard::Positive },
            Transition { from: 1, to: 0, delta: 2, guard: Guard::Always },
        ],
        bad: vec![BadState { state: 0, threshold: 1 }],
    };
    let result = run_python_prover(&safe);
    assert_eq!(result["proven"], true, "{result}");
    let certificate: InvariantCertificate = serde_json::from_value(result["certificate"].clone()).expect("certificate");
    let InvariantCertificate::OneCounterLowerBounds { lower_bounds } = &certificate else {
        panic!("unexpected certificate kind");
    };
    verify_one_counter_certificate(&safe, lower_bounds).expect("Rust verifier accepts Python certificate");
    assert_eq!(lower_bounds, &vec![2, 1]);

    let unsafe_system = OneCounterSystem {
        states: 2,
        initial_state: 0,
        initial_counter: 2,
        transitions: vec![
            Transition { from: 0, to: 1, delta: -1, guard: Guard::Positive },
            Transition { from: 1, to: 0, delta: 0, guard: Guard::Always },
        ],
        bad: vec![BadState { state: 0, threshold: 1 }],
    };
    let rejected = run_python_prover(&unsafe_system);
    assert_eq!(rejected["proven"], false, "{rejected}");
    assert!(poie_iccr::invariant_certificate::certificate_for(&unsafe_system).is_none());
}
