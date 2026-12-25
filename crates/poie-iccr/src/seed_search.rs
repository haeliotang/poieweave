// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 foundation: minimum additional equipment seed search.
//!
//! Enumerates subsets of optional initial equipment kinds in increasing
//! cardinality and asks the exact capacity solver whether the target is
//! reachable. This is a small-instance search only; search-limit results are
//! never reported as infeasible.

use crate::capacity_exact::{solve_capacity_exact, CapacityOutcome, CapacityProblem, CapacityRecipe};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeedStatus {
    /// Feasible minimum found, but some smaller candidate hit the search budget.
    Feasible,
    /// Minimum proven by exhausting all smaller candidates exactly.
    ProvenMinimal,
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
                    replay_equipment_seed(&problem, &added, &steps)
                        .map_err(|error| format!("seed witness replay failed: {error}"))?;
                    return Ok(SeedSearchResult {
                        status: if saw_limit { SeedStatus::Feasible } else { SeedStatus::ProvenMinimal },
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedCandidate {
    pub added_equipment: Vec<String>,
    pub energy_j: f64,
    pub duration_s: f64,
    pub steps: Vec<String>,
}

/// Enumerate all additional-equipment subsets (<=12 optional kinds), collect
/// optimal seeds, and return the non-dominated frontier on
/// (added equipment count, energy, duration).
pub fn seed_pareto_frontier(
    base: &CapacityProblem,
    optional_equipment: &[String],
    max_expansions: usize,
) -> Result<Vec<SeedCandidate>, String> {
    let n = optional_equipment.len();
    if n > 12 {
        return Err("seed_pareto_frontier supports at most 12 optional equipment kinds".into());
    }
    let mut candidates = Vec::new();
    for mask in 0u32..(1u32 << n) {
        let mut problem = base.clone();
        let mut added = Vec::new();
        for (index, kind) in optional_equipment.iter().enumerate() {
            if mask & (1u32 << index) != 0 {
                *problem.initial_equipment.entry(kind.clone()).or_insert(0) += 1;
                added.push(kind.clone());
            }
        }
        added.sort();
        if let CapacityOutcome::Optimal { steps, energy_j, duration_s } = solve_capacity_exact(&problem, max_expansions)
        {
            candidates.push(SeedCandidate { added_equipment: added, energy_j, duration_s, steps });
        }
    }
    let mut frontier: Vec<SeedCandidate> = Vec::new();
    for candidate in &candidates {
        let dominated = candidates.iter().any(|other| {
            other.added_equipment.len() <= candidate.added_equipment.len()
                && other.energy_j <= candidate.energy_j + 1e-9
                && other.duration_s <= candidate.duration_s + 1e-9
                && (other.added_equipment.len() < candidate.added_equipment.len()
                    || other.energy_j + 1e-9 < candidate.energy_j
                    || other.duration_s + 1e-9 < candidate.duration_s)
        });
        if !dominated {
            frontier.push(candidate.clone());
        }
    }
    frontier.sort_by(|a, b| {
        a.added_equipment
            .len()
            .cmp(&b.added_equipment.len())
            .then(a.energy_j.total_cmp(&b.energy_j))
            .then(a.duration_s.total_cmp(&b.duration_s))
    });
    Ok(frontier)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResourceSeedResult {
    pub status: SeedStatus,
    pub resource: String,
    pub required_amount: Option<u32>,
    pub steps: Option<Vec<String>>,
    pub examined: usize,
}

/// Search the minimum initial amount of one resource that makes the target
/// reachable (other initial inventory as in `base`). SearchLimit is never
/// reported as infeasible; if any amount reaches the expansion budget before a
/// feasible amount is found, the result is SearchLimit.
pub fn minimum_resource_seed(
    base: &CapacityProblem,
    resource: &str,
    max_amount: u32,
    max_expansions: usize,
) -> Result<ResourceSeedResult, String> {
    let mut saw_limit = false;
    for amount in 0..=max_amount {
        let mut problem = base.clone();
        // `amount` is the absolute initial amount for this resource.
        problem.initial_inventory.insert(resource.to_string(), amount);
        let examined = amount as usize + 1;
        match solve_capacity_exact(&problem, max_expansions) {
            CapacityOutcome::Optimal { steps, .. } => {
                replay_equipment_seed(&problem, &[], &steps)
                    .map_err(|error| format!("resource seed witness replay failed: {error}"))?;
                return Ok(ResourceSeedResult {
                    status: if saw_limit { SeedStatus::Feasible } else { SeedStatus::ProvenMinimal },
                    resource: resource.to_string(),
                    required_amount: Some(amount),
                    steps: Some(steps),
                    examined,
                });
            }
            CapacityOutcome::SearchLimit { .. } => saw_limit = true,
            CapacityOutcome::Infeasible => {}
        }
    }
    Ok(ResourceSeedResult {
        status: if saw_limit { SeedStatus::SearchLimit } else { SeedStatus::Infeasible },
        resource: resource.to_string(),
        required_amount: None,
        steps: None,
        examined: max_amount as usize + 1,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WitnessReplay {
    pub final_inventory: BTreeMap<String, u32>,
    pub final_equipment: BTreeMap<String, u32>,
    pub final_capabilities: BTreeSet<String>,
    pub energy_j: f64,
    pub duration_s: f64,
}

/// Replay a seed witness (recipe ids) step by step over a fresh copy of the
/// initial state, validating equipment, capabilities, inputs and targets.
/// This is the model-level execution witness; it is not the canonical engine.
pub fn replay_equipment_seed(
    base: &CapacityProblem,
    added_equipment: &[String],
    steps: &[String],
) -> Result<WitnessReplay, String> {
    let mut inventory = base.initial_inventory.clone();
    let mut equipment = base.initial_equipment.clone();
    for kind in added_equipment {
        *equipment.entry(kind.clone()).or_insert(0) += 1;
    }
    let mut capabilities = base.initial_capabilities.clone();
    let mut energy_j = 0.0;
    let mut duration_s = 0.0;
    for (index, step) in steps.iter().enumerate() {
        let Some(recipe) = base.recipes.iter().find(|recipe| &recipe.id == step) else {
            return Err(format!("step {index}: unknown recipe {step}"));
        };
        for (kind, need) in &recipe.equipment_requirement {
            if equipment.get(kind).copied().unwrap_or(0) < *need {
                return Err(format!("step {index} ({step}): missing equipment {kind}"));
            }
        }
        if !recipe.requires_capabilities.is_subset(&capabilities) {
            return Err(format!("step {index} ({step}): missing capability"));
        }
        for (resource, need) in &recipe.inputs {
            if inventory.get(resource).copied().unwrap_or(0) < *need {
                return Err(format!("step {index} ({step}): insufficient {resource}"));
            }
        }
        for (resource, need) in &recipe.inputs {
            *inventory.entry(resource.clone()).or_insert(0) -= *need;
        }
        for (resource, amount) in &recipe.outputs {
            *inventory.entry(resource.clone()).or_insert(0) += *amount;
        }
        for (kind, amount) in &recipe.equipment_output {
            *equipment.entry(kind.clone()).or_insert(0) += *amount;
        }
        capabilities.extend(recipe.grants_capabilities.iter().cloned());
        energy_j += recipe.energy_j;
        duration_s += recipe.duration_s;
    }
    if let Some(budget) = base.energy_budget {
        if energy_j > budget + 1e-9 {
            return Err(format!("witness energy {energy_j} exceeds budget {budget}"));
        }
    }
    for (resource, need) in &base.targets {
        if inventory.get(resource).copied().unwrap_or(0) < *need {
            return Err(format!("target {resource} not reached after witness replay"));
        }
    }
    Ok(WitnessReplay {
        final_inventory: inventory,
        final_equipment: equipment,
        final_capabilities: capabilities,
        energy_j,
        duration_s,
    })
}

pub const SMALL_INSTANCE_COUNT: usize = 100;
pub const SMALL_INSTANCE_RNG_SEED: u64 = 0x9e3779b97f4a7c15;

fn instance_recipe(id: &str, input: &str, output: &str, with_equipment: bool, kind: &str) -> CapacityRecipe {
    CapacityRecipe {
        id: id.into(),
        inputs: BTreeMap::from([(input.to_string(), 1)]),
        outputs: BTreeMap::from([(output.to_string(), 1)]),
        equipment_requirement: if with_equipment { BTreeMap::from([(kind.into(), 1)]) } else { BTreeMap::new() },
        equipment_output: BTreeMap::new(),
        grants_capabilities: BTreeSet::new(),
        requires_capabilities: BTreeSet::new(),
        energy_j: 1.0,
        duration_s: 1.0,
    }
}

/// Frozen deterministic generation rule for the 100 tiny Gate 2 seed instances.
/// Optional equipment candidates are always press-a, press-b, press-c.
pub fn small_instance_corpus() -> Vec<CapacityProblem> {
    let mut state = SMALL_INSTANCE_RNG_SEED;
    let mut corpus = Vec::with_capacity(SMALL_INSTANCE_COUNT);
    for _ in 0..SMALL_INSTANCE_COUNT {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut recipes = vec![
            instance_recipe("make-mid", "raw", "mid", (state >> 8).is_multiple_of(2), "press-a"),
            instance_recipe("make-part", "mid", "part", (state >> 16).is_multiple_of(2), "press-b"),
        ];
        if (state >> 24).is_multiple_of(2) {
            recipes.push(instance_recipe("direct-part", "raw", "part", (state >> 32).is_multiple_of(2), "press-c"));
        }
        if (state >> 48).is_multiple_of(4) {
            recipes.retain(|recipe| recipe.id == "make-mid");
        }
        corpus.push(CapacityProblem {
            initial_inventory: BTreeMap::from([("raw".to_string(), 1 + ((state >> 40) % 2) as u32)]),
            initial_equipment: BTreeMap::new(),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".to_string(), 1)]),
            recipes,
            energy_budget: None,
            equipment_capabilities: BTreeMap::new(),
        });
    }
    corpus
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
        assert_eq!(result.status, SeedStatus::ProvenMinimal);
        assert_eq!(result.added_equipment, Some(vec!["press".to_string()]));
        assert_eq!(result.steps, Some(vec!["make-part".to_string()]));
        assert!(result.examined >= 2);
        let absent = minimum_equipment_seed(&base, &["lathe".to_string()], 1000).unwrap();
        assert_eq!(absent.status, SeedStatus::Infeasible);
    }
    #[test]
    fn seed_pareto_frontier_keeps_only_non_dominated_minimum_seed() {
        let base = base_problem();
        let optional = vec!["lathe".to_string(), "press".to_string()];
        let frontier = seed_pareto_frontier(&base, &optional, 1000).unwrap();
        assert_eq!(frontier.len(), 1, "{frontier:?}");
        assert_eq!(frontier[0].added_equipment, vec!["press".to_string()]);
        assert_eq!(frontier[0].steps, vec!["make-part".to_string()]);
        assert!(frontier[0].energy_j > 0.0);
    }
    #[test]
    fn minimum_resource_seed_finds_minimum_initial_material() {
        let mut make_part = recipe("make-part", &[("iron", 2)], &[("part", 1)]);
        make_part.equipment_requirement = BTreeMap::new();
        let base = CapacityProblem {
            initial_inventory: BTreeMap::new(),
            initial_equipment: BTreeMap::new(),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".into(), 1)]),
            recipes: vec![make_part],
            energy_budget: None,
            equipment_capabilities: BTreeMap::new(),
        };
        let result = minimum_resource_seed(&base, "iron", 4, 1000).unwrap();
        assert_eq!(result.status, SeedStatus::ProvenMinimal);
        assert_eq!(result.required_amount, Some(2));
        assert_eq!(result.steps, Some(vec!["make-part".to_string()]));
        let bounded = minimum_resource_seed(&base, "iron", 1, 1000).unwrap();
        assert_eq!(bounded.status, SeedStatus::Infeasible);
    }
    #[test]
    fn seed_pareto_frontier_keeps_tradeoff_between_two_alternative_equipment() {
        let mut fast = recipe("part-with-a", &[("iron", 1)], &[("part", 1)]);
        fast.equipment_requirement = BTreeMap::from([("press-a".into(), 1)]);
        fast.energy_j = 5.0;
        fast.duration_s = 0.5;
        let mut efficient = recipe("part-with-b", &[("iron", 1)], &[("part", 1)]);
        efficient.equipment_requirement = BTreeMap::from([("press-b".into(), 1)]);
        efficient.energy_j = 1.0;
        efficient.duration_s = 2.0;
        let base = CapacityProblem {
            initial_inventory: BTreeMap::from([("iron".into(), 1)]),
            initial_equipment: BTreeMap::new(),
            initial_capabilities: BTreeSet::new(),
            targets: BTreeMap::from([("part".into(), 1)]),
            recipes: vec![fast, efficient],
            energy_budget: None,
            equipment_capabilities: BTreeMap::new(),
        };
        let frontier = seed_pareto_frontier(&base, &["press-a".to_string(), "press-b".to_string()], 1000).unwrap();
        assert_eq!(frontier.len(), 2, "both single-equipment seeds are non-dominated: {frontier:?}");
        assert_eq!(frontier[0].added_equipment, vec!["press-b".to_string()]);
        assert_eq!(frontier[1].added_equipment, vec!["press-a".to_string()]);
        assert!(frontier[0].energy_j < frontier[1].energy_j);
        assert!(frontier[0].duration_s > frontier[1].duration_s);
    }
    fn oracle_reachable(base: &CapacityProblem, added: &[String]) -> bool {
        let inventory = base.initial_inventory.clone();
        let mut equipment: BTreeSet<String> = base.initial_equipment.keys().cloned().collect();
        equipment.extend(added.iter().cloned());
        let mut queue = std::collections::VecDeque::from([inventory.clone()]);
        let mut seen: BTreeSet<Vec<(String, u32)>> = BTreeSet::new();
        seen.insert(inventory.iter().map(|(k, v)| (k.clone(), *v)).collect());
        while let Some(inv) = queue.pop_front() {
            if base.targets.iter().all(|(r, need)| inv.get(r).copied().unwrap_or(0) >= *need) {
                return true;
            }
            for recipe in &base.recipes {
                if recipe
                    .equipment_requirement
                    .iter()
                    .any(|(k, n)| equipment.iter().filter(|e| *e == k).count() < *n as usize)
                {
                    continue;
                }
                if !recipe.requires_capabilities.is_subset(&base.initial_capabilities) {
                    continue;
                }
                if recipe.inputs.iter().any(|(r, n)| inv.get(r).copied().unwrap_or(0) < *n) {
                    continue;
                }
                let mut next = inv.clone();
                for (r, n) in &recipe.inputs {
                    *next.entry(r.clone()).or_insert(0) -= *n;
                }
                for (r, n) in &recipe.outputs {
                    *next.entry(r.clone()).or_insert(0) += *n;
                }
                let key: Vec<(String, u32)> = next.iter().map(|(k, v)| (k.clone(), *v)).collect();
                if seen.insert(key) {
                    queue.push_back(next);
                }
            }
        }
        false
    }

    fn oracle_min_added(base: &CapacityProblem, optional: &[String]) -> Option<Vec<String>> {
        for size in 0..=optional.len() {
            for mask in 0u32..(1u32 << optional.len()) {
                if mask.count_ones() as usize != size {
                    continue;
                }
                let mut added = Vec::new();
                for (i, kind) in optional.iter().enumerate() {
                    if mask & (1u32 << i) != 0 {
                        added.push(kind.clone());
                    }
                }
                if oracle_reachable(base, &added) {
                    return Some(added);
                }
            }
        }
        None
    }

    #[test]
    fn small_instance_corpus_is_frozen_and_deterministic() {
        let first = small_instance_corpus();
        let second = small_instance_corpus();
        assert_eq!(first.len(), SMALL_INSTANCE_COUNT);
        assert_eq!(first, second);
        let no_part =
            first.iter().filter(|problem| !problem.recipes.iter().any(|r| r.outputs.contains_key("part"))).count();
        assert!(no_part > 0);
        assert!(first.iter().all(|problem| problem.targets.get("part") == Some(&1)));
    }

    #[test]
    fn independent_oracle_crosschecks_100_small_seed_instances() {
        let corpus = small_instance_corpus();
        assert_eq!(corpus.len(), SMALL_INSTANCE_COUNT);
        let mut feasible = 0;
        let mut infeasible = 0;
        for (case, base) in corpus.iter().enumerate() {
            let optional = vec!["press-a".to_string(), "press-b".to_string(), "press-c".to_string()];
            let got = minimum_equipment_seed(base, &optional, 100_000).unwrap();
            let oracle = oracle_min_added(base, &optional);
            match (oracle, got.status) {
                (Some(seed), SeedStatus::ProvenMinimal) => {
                    feasible += 1;
                    let added = got.added_equipment.clone().unwrap();
                    assert_eq!(added.len(), seed.len(), "case {case}: non-minimal seed {added:?} vs {seed:?}");
                    assert!(oracle_reachable(base, &added), "case {case}: oracle rejects returned seed");
                }
                (None, SeedStatus::Infeasible) => infeasible += 1,
                (oracle, status) => panic!("case {case}: oracle {oracle:?} vs solver {status:?}"),
            }
        }
        assert!(feasible > 0 && infeasible > 0, "cases must include both outcomes ({feasible}/{infeasible})");
    }
    #[test]
    fn removing_each_added_seed_component_breaks_reachability() {
        let base = base_problem();
        let optional = vec!["press".to_string(), "lathe".to_string()];
        let found = minimum_equipment_seed(&base, &optional, 1000).unwrap();
        assert_eq!(found.status, SeedStatus::ProvenMinimal);
        let seed = found.added_equipment.clone().unwrap();
        assert_eq!(seed, vec!["press".to_string()]);
        for removed in &seed {
            let reduced: Vec<String> = optional.iter().filter(|kind| *kind != removed).cloned().collect();
            let result = minimum_equipment_seed(&base, &reduced, 1000).unwrap();
            assert_eq!(
                result.status,
                SeedStatus::Infeasible,
                "removing critical seed component {removed} must make target unreachable"
            );
        }
        // Adding a redundant optional kind does not change the minimum seed.
        let mut with_extra = optional.clone();
        with_extra.push("gantry".to_string());
        let again = minimum_equipment_seed(&base, &with_extra, 1000).unwrap();
        assert_eq!(again.added_equipment, Some(vec!["press".to_string()]));
    }
    #[test]
    fn seed_search_limit_is_not_reported_as_infeasible() {
        let base = base_problem();
        let result = minimum_equipment_seed(&base, &["press".to_string()], 0).unwrap();
        assert_eq!(result.status, SeedStatus::SearchLimit);
        let resource = minimum_resource_seed(&base, "iron", 2, 0).unwrap();
        assert_eq!(resource.status, SeedStatus::SearchLimit);
    }
    #[test]
    fn seed_witness_replays_inventory_and_equipment_ledger() {
        let base = base_problem();
        let optional = vec!["press".to_string(), "lathe".to_string()];
        let found = minimum_equipment_seed(&base, &optional, 1000).unwrap();
        assert_eq!(found.status, SeedStatus::ProvenMinimal);
        let replay =
            replay_equipment_seed(&base, &found.added_equipment.clone().unwrap(), &found.steps.clone().unwrap())
                .expect("witness replay");
        assert_eq!(replay.final_inventory.get("part"), Some(&1));
        assert_eq!(replay.final_inventory.get("iron"), Some(&0));
        assert_eq!(replay.final_equipment.get("press"), Some(&1));
        assert_eq!(replay.energy_j, 1.0);
        assert_eq!(replay.duration_s, 1.0);
        // A corrupted witness (wrong final step) is rejected.
        let bad = vec!["make-part".to_string(), "make-part".to_string()];
        assert!(replay_equipment_seed(&base, &found.added_equipment.clone().unwrap(), &bad).is_err());
    }
    fn corpus_sha256() -> String {
        use sha2::{Digest, Sha256};
        let bytes = serde_json::to_vec(&small_instance_corpus()).expect("corpus serialization");
        format!("{:x}", Sha256::digest(&bytes))
    }

    #[test]
    fn small_instance_corpus_has_pinned_sha256() {
        let digest = corpus_sha256();
        assert_eq!(digest, "45fdad5607b4d687b704d4b4c69049a2af174f2e2d4b2a7d62f8708ef739145a");
    }
    #[test]
    fn witness_replay_enforces_energy_budget() {
        let mut base = base_problem();
        base.energy_budget = Some(0.5);
        let result = minimum_equipment_seed(&base, &["press".to_string()], 1000).unwrap();
        assert_eq!(result.status, SeedStatus::Infeasible);
        let error = replay_equipment_seed(&base_problem(), &["press".to_string()], &["make-part".to_string()]);
        assert!(error.is_ok());
        let mut tight = base_problem();
        tight.energy_budget = Some(0.5);
        let error = replay_equipment_seed(&tight, &["press".to_string()], &["make-part".to_string()]).unwrap_err();
        assert!(error.contains("exceeds budget"), "{error}");
    }

    /// Removing a component from a minimum seed always breaks *that* seed, but
    /// not necessarily the problem: corpus case 3 has the substitute `press-c`
    /// for `press-b`. A substitute may never be smaller than the proven minimum.
    #[test]
    fn counterfactual_removal_for_all_feasible_corpus_seeds() {
        let corpus = small_instance_corpus();
        let optional = vec!["press-a".to_string(), "press-b".to_string(), "press-c".to_string()];
        let (mut irreplaceable, mut substitutable) = (0usize, Vec::new());
        for (case, problem) in corpus.iter().enumerate() {
            let found = minimum_equipment_seed(problem, &optional, 100_000).unwrap();
            let seed = match found.status {
                SeedStatus::ProvenMinimal => found.added_equipment.clone().unwrap(),
                SeedStatus::Infeasible => continue,
                other => panic!("case {case}: unexpected status {other:?}"),
            };
            for removed in &seed {
                let rest: Vec<String> = seed.iter().filter(|kind| *kind != removed).cloned().collect();
                let within_seed = minimum_equipment_seed(problem, &rest, 100_000).unwrap();
                assert_eq!(within_seed.status, SeedStatus::Infeasible, "case {case}: {seed:?} minus {removed}");

                let others: Vec<String> = optional.iter().filter(|kind| *kind != removed).cloned().collect();
                let global = minimum_equipment_seed(problem, &others, 100_000).unwrap();
                match global.status {
                    SeedStatus::Infeasible => irreplaceable += 1,
                    SeedStatus::ProvenMinimal => {
                        let substitute = global.added_equipment.unwrap();
                        assert!(!substitute.contains(removed), "case {case}: {substitute:?}");
                        assert!(substitute.len() >= seed.len(), "case {case}: {substitute:?} beats {seed:?}");
                        substitutable.push(case);
                    }
                    other => panic!("case {case}: unexpected status {other:?}"),
                }
            }
        }
        assert!(irreplaceable > 0, "corpus must contain irreplaceable seed components");
        assert!(substitutable.contains(&3), "case 3 is the recorded counterexample to irreplaceability");
    }
}
