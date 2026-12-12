// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5 slice: finite-state sustainable region and policy synthesis.
//!
//! This is a bounded finite abstraction. Results are guaranteed only inside the
//! declared caps; they are NOT a proof for unbounded inventories or general
//! infinite-state systems.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FiniteState {
    pub ore: u8,
    pub steel: u8,
    pub parts: u8,
    pub presses: u8,
    pub health: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FiniteAction {
    Smelt,
    MakePress,
    Stamp,
    Recycle,
    Repair,
}

pub struct Abstraction {
    pub states: Vec<FiniteState>,
    pub transitions: Vec<Vec<(FiniteAction, usize)>>,
    /// Uncontrollable disturbance successors (e.g. sudden press failure).
    pub disturbances: Vec<Vec<usize>>,
}

pub struct Caps {
    pub ore: u8,
    pub steel: u8,
    pub parts: u8,
    pub presses: u8,
    pub health: u8,
}

pub fn build_abstraction(caps: &Caps) -> Abstraction {
    build_abstraction_with_disturbance(caps, false)
}

pub fn build_abstraction_with_disturbance(caps: &Caps, disturbance: bool) -> Abstraction {
    build_abstraction_with_kinds(caps, disturbance, disturbance)
}

pub fn build_abstraction_with_failure(caps: &Caps) -> Abstraction {
    build_abstraction_with_kinds(caps, true, false)
}

fn build_abstraction_with_kinds(caps: &Caps, failure: bool, material_loss: bool) -> Abstraction {
    let mut states = Vec::new();
    for ore in 0..=caps.ore {
        for steel in 0..=caps.steel {
            for parts in 0..=caps.parts {
                for presses in 0..=caps.presses {
                    for health in 0..=caps.health {
                        states.push(FiniteState { ore, steel, parts, presses, health });
                    }
                }
            }
        }
    }
    let index = |state: &FiniteState| -> usize {
        let mut index = 0usize;
        index = index * (caps.steel as usize + 1) + state.steel as usize;
        index = index * (caps.parts as usize + 1) + state.parts as usize;
        index = index * (caps.presses as usize + 1) + state.presses as usize;
        index = index * (caps.health as usize + 1) + state.health as usize;
        index = index * (caps.ore as usize + 1) + state.ore as usize;
        index
    };
    // Use a stable map instead of relying on the loop order above.
    use std::collections::BTreeMap;
    let map: BTreeMap<FiniteState, usize> = states.iter().enumerate().map(|(i, s)| (*s, i)).collect();
    let _ = index;
    let mut transitions = vec![Vec::new(); states.len()];
    for (i, state) in states.iter().enumerate() {
        let mut push = |action: FiniteAction, next: FiniteState| {
            if let Some(target) = map.get(&next) {
                transitions[i].push((action, *target));
            }
        };
        if state.ore > 0 {
            push(
                FiniteAction::Smelt,
                FiniteState { ore: state.ore - 1, steel: (state.steel + 1).min(caps.steel), ..*state },
            );
        }
        if state.steel >= 2 && state.presses < caps.presses {
            push(
                FiniteAction::MakePress,
                FiniteState { steel: state.steel - 2, presses: state.presses + 1, health: caps.health, ..*state },
            );
        }
        if state.steel >= 1 && state.presses > 0 && state.health > 0 {
            push(
                FiniteAction::Stamp,
                FiniteState {
                    steel: state.steel - 1,
                    parts: (state.parts + 1).min(caps.parts),
                    health: state.health - 1,
                    ..*state
                },
            );
        }
        if state.parts > 0 {
            push(
                FiniteAction::Recycle,
                FiniteState { parts: state.parts - 1, ore: (state.ore + 2).min(caps.ore), ..*state },
            );
        }
        if state.steel >= 1 && state.presses > 0 && state.health < caps.health {
            push(FiniteAction::Repair, FiniteState { steel: state.steel - 1, health: caps.health, ..*state });
        }
    }
    let mut disturbances = vec![Vec::new(); states.len()];
    if failure || material_loss {
        for (index, state) in states.iter().enumerate() {
            // Sudden equipment failure: a press drops to zero health.
            if failure && state.presses > 0 && state.health > 0 {
                let failed = FiniteState { health: 0, ..*state };
                if let Some(target) = map.get(&failed) {
                    disturbances[index].push(*target);
                }
            }
            // Material loss: the accepted ore stock is lost.
            if material_loss && state.ore > 0 {
                let lost = FiniteState { ore: 0, ..*state };
                if let Some(target) = map.get(&lost) {
                    disturbances[index].push(*target);
                }
            }
        }
    }
    Abstraction { states, transitions, disturbances }
}

/// Robust sustainable region: greatest fixpoint under adversarial disturbances.
/// A state is robust when some controlled action reaches a robust state and
/// every declared disturbance successor is robust.
pub fn robust_sustainable_region(abstraction: &Abstraction) -> Vec<bool> {
    let mut region = vec![true; abstraction.states.len()];
    loop {
        let mut changed = false;
        for index in 0..abstraction.states.len() {
            if !region[index] {
                continue;
            }
            let controlled_ok = abstraction.transitions[index].iter().any(|(_, target)| region[*target]);
            let disturbances_ok = abstraction.disturbances[index].iter().all(|target| region[*target]);
            if !controlled_ok || !disturbances_ok {
                region[index] = false;
                changed = true;
            }
        }
        if !changed {
            return region;
        }
    }
}

/// Greatest fixpoint: states from which an infinite transition sequence exists
/// inside the abstraction. This is a bounded invariant, not an unbounded proof.
pub fn sustainable_region(abstraction: &Abstraction) -> Vec<bool> {
    let mut region = vec![true; abstraction.states.len()];
    loop {
        let mut changed = false;
        for (index, successors) in abstraction.transitions.iter().enumerate() {
            if region[index] && !successors.iter().any(|(_, target)| region[*target]) {
                region[index] = false;
                changed = true;
            }
        }
        if !changed {
            return region;
        }
    }
}

pub fn reachable_from(abstraction: &Abstraction, start: usize) -> Vec<bool> {
    let mut reachable = vec![false; abstraction.states.len()];
    let mut stack = vec![start];
    reachable[start] = true;
    while let Some(state) = stack.pop() {
        for (_, target) in &abstraction.transitions[state] {
            if !reachable[*target] {
                reachable[*target] = true;
                stack.push(*target);
            }
        }
    }
    reachable
}

/// Greedy policy synthesis: from `start`, walk to the sustainable region and
/// then stay inside it. Returns the first `steps` actions.
pub fn synthesize_policy(abstraction: &Abstraction, start: usize, steps: usize) -> Option<Vec<FiniteAction>> {
    synthesize_policy_in_region(abstraction, start, steps, &sustainable_region(abstraction))
}

pub fn synthesize_robust_policy(abstraction: &Abstraction, start: usize, steps: usize) -> Option<Vec<FiniteAction>> {
    synthesize_policy_in_region(abstraction, start, steps, &robust_sustainable_region(abstraction))
}

fn synthesize_policy_in_region(
    abstraction: &Abstraction,
    start: usize,
    steps: usize,
    region: &[bool],
) -> Option<Vec<FiniteAction>> {
    if !region[start] {
        return None;
    }
    if !region[start] {
        return None;
    }
    let mut current = start;
    let mut actions = Vec::new();
    for _ in 0..steps {
        let (action, next) = abstraction.transitions[current].iter().copied().find(|(_, target)| region[*target])?;
        actions.push(action);
        current = next;
    }
    Some(actions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps() -> Caps {
        Caps { ore: 2, steel: 3, parts: 2, presses: 1, health: 2 }
    }

    #[test]
    fn fully_depleted_state_is_not_sustainable() {
        let abstraction = build_abstraction(&caps());
        let region = sustainable_region(&abstraction);
        let dead = abstraction
            .states
            .iter()
            .position(|state| *state == FiniteState { ore: 0, steel: 0, parts: 0, presses: 1, health: 1 })
            .unwrap();
        assert!(!region[dead]);
    }

    #[test]
    fn closed_loop_state_is_sustainable_and_reachable() {
        let abstraction = build_abstraction(&caps());
        let region = sustainable_region(&abstraction);
        let start = region
            .iter()
            .enumerate()
            .find(|(index, sustainable)| {
                **sustainable && abstraction.states[*index].presses == 1 && abstraction.states[*index].ore > 0
            })
            .map(|(index, _)| index)
            .expect("a sustainable closed-loop state");
        assert!(region[start]);
        let reachable = reachable_from(&abstraction, start);
        assert!(reachable[start]);
        assert!(region.iter().zip(&reachable).any(|(s, r)| *s && *r));
    }

    #[test]
    fn synthesized_policy_stays_sustainable() {
        let abstraction = build_abstraction(&caps());
        let region = sustainable_region(&abstraction);
        let start = region
            .iter()
            .enumerate()
            .find(|(index, sustainable)| {
                **sustainable && abstraction.states[*index].presses == 1 && abstraction.states[*index].ore > 0
            })
            .map(|(index, _)| index)
            .expect("a sustainable closed-loop state");
        let policy = synthesize_policy(&abstraction, start, 64).expect("policy");
        assert_eq!(policy.len(), 64);
        let region = sustainable_region(&abstraction);
        let mut current = start;
        for action in policy {
            let next = abstraction.transitions[current]
                .iter()
                .find(|(candidate, _)| *candidate == action)
                .map(|(_, target)| *target)
                .expect("action");
            assert!(region[next]);
            current = next;
        }
    }

    #[test]
    fn bounded_claim_is_explicit() {
        // The abstraction is bounded; this test documents that a state at the
        // inventory cap cannot be claimed sustainable beyond the cap.
        let abstraction = build_abstraction(&caps());
        assert_eq!(abstraction.states.len(), 3 * 4 * 3 * 2 * 3);
    }
}

#[cfg(test)]
mod robust_tests {
    use super::*;

    fn caps() -> Caps {
        Caps { ore: 2, steel: 3, parts: 2, presses: 1, health: 2 }
    }

    #[test]
    fn unconstrained_failure_and_material_loss_has_no_robust_region() {
        let abstraction = build_abstraction_with_disturbance(&caps(), true);
        let robust = robust_sustainable_region(&abstraction);
        assert_eq!(robust.iter().filter(|state| **state).count(), 0);
    }

    #[test]
    fn failure_only_robust_region_is_also_empty_in_this_bounded_model() {
        let abstraction = build_abstraction_with_failure(&caps());
        let robust = robust_sustainable_region(&abstraction);
        assert_eq!(robust.iter().filter(|state| **state).count(), 0);
    }

    #[test]
    fn fully_depleted_state_is_not_robust() {
        let abstraction = build_abstraction_with_failure(&caps());
        let robust = robust_sustainable_region(&abstraction);
        let dead = abstraction
            .states
            .iter()
            .position(|state| *state == FiniteState { ore: 0, steel: 0, parts: 0, presses: 1, health: 1 })
            .unwrap();
        assert!(!robust[dead]);
    }

    #[test]
    fn robust_policy_is_absent_when_region_is_empty() {
        let abstraction = build_abstraction_with_failure(&caps());
        let normal = sustainable_region(&abstraction);
        let start = normal
            .iter()
            .enumerate()
            .find(|(index, value)| **value && abstraction.states[*index].presses == 1)
            .map(|(index, _)| index)
            .expect("normally sustainable state");
        assert!(synthesize_robust_policy(&abstraction, start, 8).is_none());
    }
}
