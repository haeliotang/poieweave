// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 8 slice: versioned, machine-readable ICCR capability-closure report.

use crate::bootstrap::{minimal_bootstraps, BootstrapCandidate, BootstrapSolution};
use crate::closure::{closure, ClosureReport};
use crate::executable::{executable_bootstraps, ExecutableWitness, Target};
use crate::model::Hypergraph;
use crate::reproduction::{initial_state, run_cycles, ReproductionRun};
use crate::sustainability::{analyze, Invariants, SustainabilityReport};
use serde::{Deserialize, Serialize};

pub const REPORT_SCHEMA: &str = "poie.iccr-report/1";
pub const MODEL_SPEC_VERSION: &str = "iccr-model/1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportConfig {
    #[serde(default)]
    pub target_capabilities: Vec<String>,
    #[serde(default)]
    pub candidates: Vec<BootstrapCandidate>,
    #[serde(default = "default_cycles")]
    pub cycles: u32,
    #[serde(default = "default_firings")]
    pub max_firings: u32,
    #[serde(default = "default_subsets")]
    pub max_subsets: u64,
    #[serde(default = "default_depth")]
    pub max_depth: u32,
    #[serde(default = "default_states")]
    pub max_states: u64,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub min_energy: f64,
}

fn default_cycles() -> u32 {
    8
}
fn default_firings() -> u32 {
    16
}
fn default_subsets() -> u64 {
    4096
}
fn default_depth() -> u32 {
    8
}
fn default_states() -> u64 {
    100_000
}

impl Default for ReportConfig {
    fn default() -> Self {
        Self {
            target_capabilities: Vec::new(),
            candidates: Vec::new(),
            cycles: default_cycles(),
            max_firings: default_firings(),
            max_subsets: default_subsets(),
            max_depth: default_depth(),
            max_states: default_states(),
            required_capabilities: Vec::new(),
            min_energy: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IccrReport {
    pub schema: String,
    pub spec_version: String,
    pub graph_fnv1a64: String,
    pub closure: ClosureReport,
    pub bootstrap: Vec<BootstrapSolution>,
    pub bootstrap_search_limit: Option<u64>,
    pub executable_witnesses: Vec<ExecutableWitness>,
    pub executable_search_limit: Option<String>,
    pub reproduction: ReproductionRun,
    pub sustainability: SustainabilityReport,
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn build_report(graph: &Hypergraph, graph_bytes: &[u8], config: &ReportConfig) -> IccrReport {
    let structural = closure(graph);
    let target: std::collections::BTreeSet<String> = config.target_capabilities.iter().cloned().collect();
    let (bootstrap, bootstrap_limit) = match minimal_bootstraps(graph, &target, &config.candidates, config.max_subsets)
    {
        Ok(report) => (report.solutions, None),
        Err(crate::bootstrap::BootstrapError::SearchLimit { limit }) => (Vec::new(), Some(limit)),
        Err(_) => (Vec::new(), Some(0)),
    };
    let executable_target = Target { capabilities: target.clone(), resources: std::collections::BTreeMap::new() };
    let (witnesses, executable_limit) = match executable_bootstraps(
        graph,
        &executable_target,
        &config.candidates,
        config.max_subsets,
        config.max_depth,
        config.max_states,
    ) {
        Ok(search) => (search.solutions, None),
        Err(error) => (Vec::new(), Some(format!("{error:?}"))),
    };
    let start = initial_state(graph);
    let reproduction = run_cycles(graph, &start, config.cycles, config.max_firings);
    let invariants = Invariants {
        required_capabilities: config.required_capabilities.iter().cloned().collect(),
        min_inventory: std::collections::BTreeMap::from([("energy".to_string(), config.min_energy)]),
        min_health: 0.2,
    };
    let sustainability = analyze(graph, &start, config.cycles, config.max_firings, &invariants);
    IccrReport {
        schema: REPORT_SCHEMA.into(),
        spec_version: MODEL_SPEC_VERSION.into(),
        graph_fnv1a64: format!("{:016x}", fnv1a64(graph_bytes)),
        closure: structural,
        bootstrap,
        bootstrap_search_limit: bootstrap_limit,
        executable_witnesses: witnesses,
        executable_search_limit: executable_limit,
        reproduction,
        sustainability,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn graph() -> Hypergraph {
        let mut make = Recipe {
            id: "make".into(),
            inputs: vec![Quantity { resource: "ore".into(), amount: 1.0 }],
            outputs: vec![Quantity { resource: "part".into(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::from(["stamp".into()]),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        };
        let _ = &mut make;
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![crate::model::EquipmentInstance {
                id: "p1".into(),
                kind: "press".into(),
                health: 1.0,
                verified: true,
            }],
            recipes: vec![make],
            initial_inventory: BTreeMap::from([("ore".into(), 2.0)]),
        }
    }

    #[test]
    fn report_is_deterministic_and_hashed() {
        let graph = graph();
        let bytes = serde_json::to_vec(&graph).unwrap();
        let first = build_report(&graph, &bytes, &ReportConfig::default());
        let second = build_report(&graph, &bytes, &ReportConfig::default());
        assert_eq!(first, second);
        assert_eq!(first.graph_fnv1a64.len(), 16);
        assert_eq!(first.schema, REPORT_SCHEMA);
        assert!(first.reproduction.cycles.len() == 8);
    }
}
