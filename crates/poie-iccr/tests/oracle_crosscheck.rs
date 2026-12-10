// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 6 slice: cross-check the Rust structural closure and bootstrap search
//! against an independent Python reference implementation on pre-registered
//! cases. The oracle is a separate program; it does not call the Rust crate.

use poie_iccr::bootstrap::{minimal_bootstraps, BootstrapCandidate};
use poie_iccr::closure::closure;
use poie_iccr::executable::{executable_bootstraps, Target};
use poie_iccr::Hypergraph;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Deserialize)]
struct Case {
    graph: Hypergraph,
    #[serde(default)]
    target_capabilities: Vec<String>,
    #[serde(default)]
    candidates: Vec<BootstrapCandidate>,
    #[serde(default = "default_subsets")]
    max_subsets: u64,
}

fn default_subsets() -> u64 {
    1000
}

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn oracle(case: &Path) -> serde_json::Value {
    let script = repo_root().join("audit/iccr/phase2/oracle.py");
    let output = Command::new("python3")
        .arg(script)
        .arg(case)
        .output()
        .expect("python3 must be available for the independent oracle");
    assert!(output.status.success(), "oracle failed: {}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("oracle JSON")
}

fn strings(value: &serde_json::Value, key: &str) -> BTreeSet<String> {
    value[key].as_array().expect("array").iter().map(|item| item.as_str().unwrap().to_string()).collect()
}

#[test]
fn rust_matches_python_oracle_on_preregistered_cases() {
    let cases = ["equipment_gate", "alternative_kits", "deadlock", "recursive_press"];
    for name in cases {
        let case_path = repo_root().join(format!("audit/iccr/phase2/cases/{name}.json"));
        let raw = std::fs::read_to_string(&case_path).expect("case file");
        let case: Case = serde_json::from_str(&raw).expect("case JSON");
        let expected = oracle(&case_path);
        let rust_closure = closure(&case.graph);
        let expected_closure = &expected["closure"];
        assert_eq!(rust_closure.capabilities, strings(expected_closure, "capabilities"), "{name}: capabilities");
        assert_eq!(
            rust_closure.producible_resources,
            strings(expected_closure, "producible_resources"),
            "{name}: resources"
        );
        assert_eq!(
            rust_closure.producible_equipment,
            strings(expected_closure, "producible_equipment"),
            "{name}: equipment"
        );
        let target: BTreeSet<String> = case.target_capabilities.iter().cloned().collect();
        let rust_report =
            minimal_bootstraps(&case.graph, &target, &case.candidates, case.max_subsets).expect("bootstrap search");
        let mut rust_solutions: Vec<Vec<String>> =
            rust_report.solutions.into_iter().map(|solution| solution.candidate_ids).collect();
        rust_solutions.sort();
        let expected_solutions: Vec<Vec<String>> = expected["bootstraps"]
            .as_array()
            .expect("bootstraps")
            .iter()
            .map(|solution| solution.as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect())
            .collect();
        assert_eq!(rust_solutions, expected_solutions, "{name}: bootstraps");
        let executable_target = Target { capabilities: target.clone(), resources: Default::default() };
        let executable =
            executable_bootstraps(&case.graph, &executable_target, &case.candidates, case.max_subsets, 8, 100_000)
                .expect("executable search");
        let mut rust_executable: Vec<Vec<String>> =
            executable.solutions.into_iter().map(|witness| witness.candidate_ids).collect();
        rust_executable.sort();
        let expected_executable: Vec<Vec<String>> = expected["executable"]
            .as_array()
            .expect("executable")
            .iter()
            .map(|solution| solution.as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect())
            .collect();
        assert_eq!(rust_executable, expected_executable, "{name}: executable");
    }
}

#[test]
fn randomized_cross_implementation_agreement() {
    let mut seed = 0x5eed_u64;
    for case_index in 0..20 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let nodes = 2 + (seed % 4) as usize;
        let mut resources = vec!["r0".to_string()];
        let mut recipes = Vec::new();
        for index in 0..nodes {
            let next = format!("r{}", index + 1);
            resources.push(next.clone());
            recipes.push(serde_json::json!({
                "id": format!("step{index}"),
                "inputs": [{"resource": format!("r{index}"), "amount": 1.0}],
                "outputs": [{"resource": next, "amount": 1.0}],
                "outputs_equipment": [],
                "requires_capabilities": [],
                "requires_equipment": [],
                "duration_s": 1.0,
                "energy_j": 0.0,
                "waste": [],
                "verified": true
            }));
        }
        let make_equipment = seed.is_multiple_of(2);
        let equipment_types = if make_equipment {
            serde_json::json!({"machine": {"id": "machine", "capabilities": ["make"], "initial_health": 1.0, "min_health": 0.2, "wear_per_use": 0.0}})
        } else {
            serde_json::json!({})
        };
        let equipment = if make_equipment && !seed.is_multiple_of(3) {
            serde_json::json!([{"id": "m1", "kind": "machine", "health": 1.0, "verified": true}])
        } else {
            serde_json::json!([])
        };
        let candidates = if make_equipment {
            serde_json::json!([{"id": "machine-kit", "items": [{"type": "equipment", "kind": "machine"}]}])
        } else {
            serde_json::json!([])
        };
        let target_capabilities = if make_equipment { serde_json::json!(["make"]) } else { serde_json::json!([]) };
        let case = serde_json::json!({
            "graph": {
                "resources": resources,
                "equipment_types": equipment_types,
                "equipment": equipment,
                "recipes": recipes,
                "initial_inventory": {"r0": (seed % 3) as f64}
            },
            "target_capabilities": target_capabilities,
            "candidates": candidates,
            "max_subsets": 256,
            "max_depth": 8,
            "max_states": 20000
        });
        let path = std::env::temp_dir().join(format!("iccr-oracle-random-{}-{case_index}.json", std::process::id()));
        std::fs::write(&path, serde_json::to_vec(&case).unwrap()).unwrap();
        let expected = oracle(&path);
        let parsed: Case = serde_json::from_value(case).unwrap();
        let rust_closure = closure(&parsed.graph);
        assert_eq!(rust_closure.capabilities, strings(&expected["closure"], "capabilities"), "case {case_index} caps");
        assert_eq!(
            rust_closure.producible_resources,
            strings(&expected["closure"], "producible_resources"),
            "case {case_index} resources"
        );
        let target: BTreeSet<String> = parsed.target_capabilities.iter().cloned().collect();
        let report = minimal_bootstraps(&parsed.graph, &target, &parsed.candidates, parsed.max_subsets).unwrap();
        let mut rust_solutions: Vec<Vec<String>> =
            report.solutions.into_iter().map(|solution| solution.candidate_ids).collect();
        rust_solutions.sort();
        let expected_solutions: Vec<Vec<String>> = expected["bootstraps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|solution| solution.as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect())
            .collect();
        assert_eq!(rust_solutions, expected_solutions, "case {case_index} bootstraps");
        let executable_target = Target { capabilities: target.clone(), resources: Default::default() };
        let executable = executable_bootstraps(&parsed.graph, &executable_target, &parsed.candidates, 256, 8, 20_000)
            .expect("executable search");
        let mut rust_executable: Vec<Vec<String>> =
            executable.solutions.into_iter().map(|witness| witness.candidate_ids).collect();
        rust_executable.sort();
        let expected_executable: Vec<Vec<String>> = expected["executable"]
            .as_array()
            .unwrap()
            .iter()
            .map(|solution| solution.as_array().unwrap().iter().map(|id| id.as_str().unwrap().to_string()).collect())
            .collect();
        assert_eq!(rust_executable, expected_executable, "case {case_index} executable");
        let _ = std::fs::remove_file(&path);
    }
}
