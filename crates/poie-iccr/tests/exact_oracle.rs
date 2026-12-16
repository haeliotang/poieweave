// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::exact_plan::{exact_plan, ExactOutcome};
use poie_iccr::model::{Hypergraph, Quantity, Recipe};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn random_graph(seed: u64) -> Hypergraph {
    let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        state
    };
    let names = ["a", "b", "c", "t"];
    let mut resources: BTreeSet<String> = names.iter().map(|name| name.to_string()).collect();
    resources.insert("ore".into());
    let mut recipes = Vec::new();
    let mut previous = "ore".to_string();
    for name in names {
        // Guaranteed producer from the previous resource.
        let mut guaranteed = Recipe {
            id: format!("make-{name}-chain"),
            inputs: vec![Quantity { resource: previous.clone(), amount: 1.0 }],
            outputs: vec![Quantity { resource: name.to_string(), amount: 1.0 }],
            outputs_equipment: vec![],
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 1.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        };
        guaranteed.verified = true;
        recipes.push(guaranteed);
        // Random alternative producer (may be cheaper or costlier).
        if next() % 2 == 0 {
            let source = if next() % 2 == 0 { "ore".to_string() } else { previous.clone() };
            let amount = 1.0 + (next() % 2) as f64;
            recipes.push(Recipe {
                id: format!("make-{name}-alt"),
                inputs: vec![Quantity { resource: source, amount }],
                outputs: vec![Quantity { resource: name.to_string(), amount: 1.0 }],
                outputs_equipment: vec![],
                requires_capabilities: BTreeSet::new(),
                requires_equipment: vec![],
                duration_s: 1.0,
                energy_j: 0.0,
                waste: vec![],
                verified: true,
            });
        }
        previous = name.to_string();
    }
    Hypergraph {
        resources,
        equipment_types: BTreeMap::new(),
        equipment: vec![],
        recipes,
        initial_inventory: BTreeMap::from([("ore".into(), 4.0)]),
    }
}

/// Independent uniform-cost search over integer inventory states; returns the
/// minimum number of recipe runs to obtain target >= 1.
fn brute_force_min_runs(graph: &Hypergraph, target: &str) -> Option<u32> {
    let mut initial: BTreeMap<String, u64> =
        graph.initial_inventory.iter().map(|(resource, amount)| (resource.clone(), amount.round() as u64)).collect();
    let max_inventory = 8u64;
    let mut queue = VecDeque::from([(initial.clone(), 0u32)]);
    let mut seen: BTreeSet<Vec<u64>> = BTreeSet::new();
    let resources: Vec<String> = graph.resources.iter().cloned().collect();
    let snapshot = |inventory: &BTreeMap<String, u64>| -> Vec<u64> {
        resources.iter().map(|resource| inventory.get(resource).copied().unwrap_or(0)).collect()
    };
    initial.entry(target.to_string()).or_insert(0);
    seen.insert(snapshot(&initial));
    while let Some((inventory, cost)) = queue.pop_front() {
        if inventory.get(target).copied().unwrap_or(0) >= 1 {
            return Some(cost);
        }
        if cost >= 12 {
            continue;
        }
        for recipe in &graph.recipes {
            let mut next = inventory.clone();
            let mut applicable = true;
            for input in &recipe.inputs {
                let need = input.amount.round() as u64;
                let have = next.get(&input.resource).copied().unwrap_or(0);
                if have < need {
                    applicable = false;
                    break;
                }
                next.insert(input.resource.clone(), have - need);
            }
            if !applicable {
                continue;
            }
            let mut within = true;
            for output in &recipe.outputs {
                let amount = output.amount.round() as u64;
                let have = next.get(&output.resource).copied().unwrap_or(0) + amount;
                if have > max_inventory {
                    within = false;
                    break;
                }
                next.insert(output.resource.clone(), have);
            }
            if !within {
                continue;
            }
            let key = snapshot(&next);
            if seen.insert(key) {
                queue.push_back((next, cost + 1));
            }
        }
    }
    None
}

#[test]
fn random_small_dag_exact_matches_independent_brute_force_oracle() {
    for seed in 1..=8u64 {
        let graph = random_graph(seed);
        let target = BTreeMap::from([("t".to_string(), 1)]);
        let oracle = brute_force_min_runs(&graph, "t");
        let outcome = exact_plan(&graph, &target, 12, 200_000);
        match (oracle, outcome) {
            (Some(cost), ExactOutcome::Optimal { cost: exact, .. }) => {
                assert_eq!(exact, cost, "seed {seed}: exact cost must equal brute-force optimum");
            }
            (None, ExactOutcome::Infeasible) => {}
            (Some(cost), other) => panic!("seed {seed}: oracle {cost}, exact {other:?}"),
            (None, other) => panic!("seed {seed}: oracle infeasible, exact {other:?}"),
        }
    }
}
