// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 foundation: minimum additional equipment seed search.
//!
//! Enumerates subsets of optional initial equipment kinds in increasing
//! cardinality and asks the exact capacity solver whether the target is
//! reachable. This is a small-instance search only; search-limit results are
//! never reported as infeasible.

use crate::capacity_exact::{solve_capacity_exact, CapacityOutcome, CapacityProblem};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeedStatus {
    Feasible,
    Infeasible,
    SearchLimit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedSearchResult {
    pub status: SeedStatus,
    /// Additional initial equipment kinds in the minimum feasible seed (when Feasible).
    pub added_equipment: Option<Vec<String>>,
    /// Exact plan steps for the witness (when Feasible).
    pub steps: Option<Vec<String>>,
    /// Number of candidate subsets evaluated.
    pub examined: usize,
}

/// Search for the minimum-cardinality subset of `optional_equipment` that,
/// added to the base initial equipment, makes the target reachable.
pub fn minimum_equipment_seed(
    base: &CapacityProblem,
    optional_equipment: &[String],
    max_expansions: usize,
) -> Result<SeedSearchResult, String> {
    let n = optional_equipment.len();
    if n > 16 {
        return Err("minimum_equipment_seed supports at most 16 optional equipment kinds".into());
    }
    let mut examined = 0usize;
    let mut saw_limit = false;
    let mut sorted = optional_equipment.to_vec();
    sorted.sort();
    sorted.dedup();
    for size in 0..=sorted.len() {
        for mask in 0u32..(1u32 << n) {
            if mask.count_ones() as usize != size {
                continue;
            }
            let mut problem = base.clone();
            let mut added = Vec::new();
            for (index, kind) in optional_equipment.iter().enumerate() {
                if mask & (1u32 << index) != 0 {
                    *problem.initial_equipment.entry(kind.clone()).or_insert(0) += 1;
                    added.push(kind.clone());
                }
            }
            added.sort();
            examined += 1;
            match solve_capacity_exact(&problem, max_expansions) {
                CapacityOutcome::Optimal { steps, .. } => {
                    return Ok(SeedSearchResult {
                        status: SeedStatus::Feasible,
                        added_equipment: Some(added),
                        steps: Some(steps),
                        examined,
                    });
                }
                CapacityOutcome::SearchLimit { .. } => saw_limit = true,
                CapacityOutcome::Infeasible => {}
            }
        }
    }
    Ok(SeedSearchResult {
        status: if saw_limit { SeedStatus::SearchLimit } else { SeedStatus::Infeasible },
        added_equipment: None,
        steps: None,
        examined,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capacity_exact::CapacityRecipe;
    use std::collections::{BTreeMap, BTreeSet};

    fn recipe(id: &str, inputs: &[(&str, u32)], outputs: &[(&str, u32)]) -> CapacityRecipe {
        CapacityRecipe {
            id: id.into(),
            inputs: inputs.iter().map(|(name, amount)| (name.to_string(), *amount)).collect(),
            outputs: outputs.iter().map(|(name, amount)| (name.to_string(), *amount)).collect(),
            equipment_requirement: BTreeMap::new(),
            equipment_output: BTreeMap::new(),
            grants_capabilities: BTreeSet::new(),
            requires_capabilities: BTreeSet::new(),
            energy_j: 1.0,
            duration_s: 1.0,
        }
    }

    fn base_problem() -> CapacityProblem {
        let mut make_part = recipe("make-part", &[("iron", 1)], &[("part", 1)]);
        make_part.equipment_requirement = BTreeMap::from([("press".into(), 1)]);
        CapacityProblem {
            initial_inventory: BTreeMap::from([("iron".into(), 1)]),
            initial_equipment: BTreeMap::new(),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".into(), 1)]),
            recipes: vec![make_part],
            energy_budget: None,
            equipment_capabilities: BTreeMap::new(),
        }
    }

    #[test]
    fn minimum_equipment_seed_finds_smallest_feasible_seed() {
        let base = base_problem();
        let optional = vec!["lathe".to_string(), "press".to_string(), "gantry".to_string()];
        let result = minimum_equipment_seed(&base, &optional, 1000).unwrap();
        assert_eq!(result.status, SeedStatus::Feasible);
        assert_eq!(result.added_equipment, Some(vec!["press".to_string()]));
        assert_eq!(result.steps, Some(vec!["make-part".to_string()]));
        assert!(result.examined >= 2);
        let absent = minimum_equipment_seed(&base, &["lathe".to_string()], 1000).unwrap();
        assert_eq!(absent.status, SeedStatus::Infeasible);
    }
}
