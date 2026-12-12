// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5 slice: inductive lower-bound invariants for an unbounded-counter
//! recycling policy. The counters have no upper bound; the invariant is a
//! conservative feasible domain, not a complete reachability proof.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Counter {
    Ore,
    Steel,
    Parts,
    Health,
}

pub const COUNTERS: [Counter; 4] = [Counter::Ore, Counter::Steel, Counter::Parts, Counter::Health];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Add(i64),
    SetTo(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionSpec {
    pub name: &'static str,
    /// Lower bounds that enable the action.
    pub preconditions: BTreeMap<Counter, u64>,
    pub effects: BTreeMap<Counter, Effect>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CyclePolicy {
    pub actions: Vec<ActionSpec>,
    pub initial: BTreeMap<Counter, u64>,
}

/// Per-step lower bounds: `counter >= bound`.
pub type Invariant = Vec<BTreeMap<Counter, u64>>;

pub fn policy() -> CyclePolicy {
    let smelt = ActionSpec {
        name: "smelt",
        preconditions: BTreeMap::from([(Counter::Ore, 1)]),
        effects: BTreeMap::from([(Counter::Ore, Effect::Add(-1)), (Counter::Steel, Effect::Add(1))]),
    };
    let stamp = ActionSpec {
        name: "stamp",
        preconditions: BTreeMap::from([(Counter::Steel, 1), (Counter::Health, 1)]),
        effects: BTreeMap::from([
            (Counter::Steel, Effect::Add(-1)),
            (Counter::Parts, Effect::Add(1)),
            (Counter::Health, Effect::Add(-1)),
        ]),
    };
    let recycle = ActionSpec {
        name: "recycle",
        preconditions: BTreeMap::from([(Counter::Parts, 1)]),
        effects: BTreeMap::from([(Counter::Parts, Effect::Add(-1)), (Counter::Ore, Effect::Add(2))]),
    };
    let repair = ActionSpec {
        name: "repair",
        preconditions: BTreeMap::from([(Counter::Steel, 1)]),
        effects: BTreeMap::from([(Counter::Steel, Effect::Add(-1)), (Counter::Health, Effect::SetTo(2))]),
    };
    let smelt2 = smelt.clone();
    CyclePolicy {
        actions: vec![smelt, stamp, recycle, smelt2, repair],
        initial: BTreeMap::from([(Counter::Ore, 2), (Counter::Steel, 1), (Counter::Parts, 0), (Counter::Health, 1)]),
    }
}

pub fn without_recycle() -> CyclePolicy {
    let mut policy = policy();
    policy.actions.retain(|action| action.name != "recycle");
    policy
}

/// Conservative check: the invariant holds initially, enables every action it
/// reaches, and is preserved by every action on the unbounded counters.
pub fn is_inductive(policy: &CyclePolicy, invariant: &Invariant) -> bool {
    if invariant.len() != policy.actions.len() + 1 {
        return false;
    }
    if invariant[0].iter().any(|(counter, bound)| policy.initial.get(counter).copied().unwrap_or(0) < *bound) {
        return false;
    }
    for (index, action) in policy.actions.iter().enumerate() {
        let current = &invariant[index];
        for (counter, required) in &action.preconditions {
            if current.get(counter).copied().unwrap_or(0) < *required {
                return false;
            }
        }
        let next = &invariant[index + 1];
        for counter in COUNTERS {
            let lower = current.get(&counter).copied().unwrap_or(0);
            let resulting = match action.effects.get(&counter) {
                Some(Effect::Add(delta)) => (lower as i64 + delta).max(0) as u64,
                Some(Effect::SetTo(value)) => *value,
                None => lower,
            };
            if resulting < next.get(&counter).copied().unwrap_or(0) {
                return false;
            }
        }
    }
    true
}

/// Search a small template family of uniform lower bounds and return the
/// greatest inductive one (most permissive conservative feasible domain).
pub fn conservative_domain(policy: &CyclePolicy) -> Option<Invariant> {
    let n = policy.actions.len();
    let mut bounds: Invariant = vec![BTreeMap::new(); n];
    for (index, action) in policy.actions.iter().enumerate() {
        bounds[index] = action.preconditions.clone();
    }
    // Backward propagation around the cycle: a step needing `need` after an
    // additive negative effect needs at least `need - delta` before it.
    for _ in 0..256 {
        let mut changed = false;
        for index in 0..n {
            let next = (index + 1) % n;
            for counter in COUNTERS {
                let need_next = bounds[next].get(&counter).copied().unwrap_or(0);
                match policy.actions[index].effects.get(&counter) {
                    Some(Effect::Add(delta)) => {
                        let required = (need_next as i64 - delta).max(0) as u64;
                        if bounds[index].get(&counter).copied().unwrap_or(0) < required {
                            bounds[index].insert(counter, required);
                            changed = true;
                        }
                    }
                    Some(Effect::SetTo(value)) => {
                        if *value < need_next {
                            return None;
                        }
                    }
                    None => {
                        if bounds[index].get(&counter).copied().unwrap_or(0) < need_next {
                            bounds[index].insert(counter, need_next);
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            let mut full = bounds.clone();
            for step in &mut full {
                for counter in COUNTERS {
                    step.entry(counter).or_insert(0);
                }
            }
            full.push(full[0].clone());
            let ok = is_inductive(policy, &full);
            if ok {
                return Some(full);
            }
            return None;
        }
        if bounds.iter().flat_map(|step| step.values()).any(|value| *value > 64) {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulate(policy: &CyclePolicy, cycles: usize) -> BTreeMap<Counter, u64> {
        let mut state = policy.initial.clone();
        for _ in 0..cycles {
            for action in &policy.actions {
                for (counter, required) in &action.preconditions {
                    assert!(
                        state.get(counter).copied().unwrap_or(0) >= *required,
                        "precondition {} on {:?}",
                        action.name,
                        counter
                    );
                }
                for (counter, effect) in &action.effects {
                    let value = state.get(counter).copied().unwrap_or(0);
                    let updated = match effect {
                        Effect::Add(delta) => (value as i64 + delta).max(0) as u64,
                        Effect::SetTo(value) => *value,
                    };
                    state.insert(*counter, updated);
                }
            }
        }
        state
    }

    #[test]
    fn recycling_policy_has_conservative_domain() {
        let policy = policy();
        let bounds = conservative_domain(&policy).expect("domain");
        let max = |counter: Counter| bounds.iter().map(|step| step[&counter]).max().unwrap_or(0);
        assert!(max(Counter::Ore) >= 1);
        assert!(max(Counter::Steel) >= 1);
    }

    #[test]
    fn removing_recycling_removes_the_domain() {
        let policy = without_recycle();
        assert!(conservative_domain(&policy).is_none());
    }

    #[test]
    fn simulated_unbounded_policy_stays_above_bounds() {
        let policy = policy();
        let bounds = conservative_domain(&policy).expect("domain");
        let state = simulate(&policy, 1000);
        for counter in [Counter::Ore, Counter::Steel, Counter::Parts, Counter::Health] {
            assert!(state[&counter] >= bounds[0][&counter]);
        }
    }
}
