// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5 slice: conservative safety proof for a one-counter infinite-state
//! subclass with non-negative guarded transitions.
//!
//! The proof computes the minimum reachable counter value per control state via
//! min-plus shortest paths (detecting negative cycles) and checks that those
//! lower bounds form an inductive invariant. A bad state is proven unreachable
//! only when the inductive lower bound excludes it; otherwise the result is
//! explicitly `NotProven` (conservative, never an unsafe claim).

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Guard {
    /// Transition always enabled.
    Always,
    /// Transition requires counter >= 1.
    Positive,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub from: usize,
    pub to: usize,
    pub delta: i64,
    pub guard: Guard,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BadState {
    pub state: usize,
    /// Bad when counter < threshold (reachable counter strictly below threshold).
    pub threshold: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OneCounterSystem {
    pub states: usize,
    pub initial_state: usize,
    pub initial_counter: u64,
    pub transitions: Vec<Transition>,
    pub bad: Vec<BadState>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyResult {
    Proven { lower_bounds: Vec<i64> },
    NotProven { reason: String },
}

impl OneCounterSystem {
    /// Minimum reachable counter per state via Bellman-Ford on transition
    /// weights. Negative cycles reachable from the initial state mean the
    /// counter can fall below zero (or unbounded below), so the invariant is
    /// not proven by this method.
    fn min_counter_per_state(&self) -> Result<Vec<i64>, String> {
        let mut distance = vec![i64::MAX / 4; self.states];
        distance[self.initial_state] = self.initial_counter as i64;
        for _ in 0..self.states {
            let mut changed = false;
            for transition in &self.transitions {
                if distance[transition.from] >= i64::MAX / 8 {
                    continue;
                }
                let candidate = distance[transition.from] + transition.delta;
                if candidate < distance[transition.to] {
                    distance[transition.to] = candidate;
                    changed = true;
                }
            }
            if !changed {
                return Ok(distance);
            }
        }
        let mut reachable = vec![false; self.states];
        reachable[self.initial_state] = true;
        let mut queue = VecDeque::from([self.initial_state]);
        while let Some(state) = queue.pop_front() {
            for transition in &self.transitions {
                if transition.from == state && !reachable[transition.to] {
                    reachable[transition.to] = true;
                    queue.push_back(transition.to);
                }
            }
        }
        let mut negative_cycle_states = Vec::new();
        for transition in &self.transitions {
            if reachable[transition.from] && distance[transition.to] > distance[transition.from] + transition.delta {
                negative_cycle_states.push(transition.from);
            }
        }
        if negative_cycle_states.is_empty() {
            Ok(distance)
        } else {
            Err(format!("reachable negative cycle near states {negative_cycle_states:?}"))
        }
    }

    /// Sound lower-bound invariant: counter >= lower_bounds[state] for every
    /// reachable configuration. Guarded transitions are checked at their
    /// weakest enabled counter value.
    fn is_inductive(&self, lower_bounds: &[i64]) -> bool {
        if lower_bounds[self.initial_state] > self.initial_counter as i64 {
            return false;
        }
        for transition in &self.transitions {
            let source = lower_bounds[transition.from];
            let weakest = match transition.guard {
                Guard::Always => source,
                Guard::Positive => source.max(1),
            };
            let expected = weakest + transition.delta;
            if expected < 0 {
                return false;
            }
            if lower_bounds[transition.to] > expected {
                return false;
            }
        }
        true
    }

    pub fn prove_safety(&self) -> SafetyResult {
        if self.states == 0 || self.initial_state >= self.states {
            return SafetyResult::NotProven { reason: "invalid initial state".into() };
        }
        if self.transitions.iter().any(|transition| transition.from >= self.states || transition.to >= self.states) {
            return SafetyResult::NotProven { reason: "transition references unknown state".into() };
        }
        let lower_bounds = match self.min_counter_per_state() {
            Ok(bounds) => bounds,
            Err(reason) => return SafetyResult::NotProven { reason },
        };
        if lower_bounds.iter().any(|bound| *bound < 0) {
            return SafetyResult::NotProven { reason: "lower bound below zero".into() };
        }
        if !self.is_inductive(&lower_bounds) {
            return SafetyResult::NotProven { reason: "computed bounds are not inductive".into() };
        }
        for bad in &self.bad {
            if bad.state >= self.states {
                return SafetyResult::NotProven { reason: "bad state unknown".into() };
            }
            if (lower_bounds[bad.state] as u64) < bad.threshold {
                return SafetyResult::NotProven {
                    reason: format!(
                        "bad state {} not excluded: lower bound {} < {}",
                        bad.state, lower_bounds[bad.state], bad.threshold
                    ),
                };
            }
        }
        SafetyResult::Proven { lower_bounds }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn safe_recycling_system() -> OneCounterSystem {
        // Two-state cycle: state 0 consume (-1), state 1 refill (+2), always
        // remainder >= 1; bad state 0 with counter below 1.
        OneCounterSystem {
            states: 2,
            initial_state: 0,
            initial_counter: 2,
            transitions: vec![
                Transition { from: 0, to: 1, delta: -1, guard: Guard::Positive },
                Transition { from: 1, to: 0, delta: 2, guard: Guard::Always },
            ],
            bad: vec![BadState { state: 0, threshold: 1 }],
        }
    }

    #[test]
    fn safe_cycle_is_proven_with_lower_bounds() {
        let result = safe_recycling_system().prove_safety();
        match result {
            SafetyResult::Proven { lower_bounds } => {
                assert_eq!(lower_bounds, vec![2, 1]);
            }
            other => panic!("expected proof, got {other:?}"),
        }
    }

    #[test]
    fn draining_cycle_is_not_proven() {
        let system = OneCounterSystem {
            states: 2,
            initial_state: 0,
            initial_counter: 2,
            transitions: vec![
                Transition { from: 0, to: 1, delta: -1, guard: Guard::Positive },
                Transition { from: 1, to: 0, delta: 0, guard: Guard::Always },
            ],
            bad: vec![BadState { state: 0, threshold: 1 }],
        };
        assert!(matches!(system.prove_safety(), SafetyResult::NotProven { .. }));
    }

    #[test]
    fn reachable_low_counter_bad_state_is_not_proven() {
        let mut system = safe_recycling_system();
        system.initial_counter = 1;
        system.bad = vec![BadState { state: 0, threshold: 2 }];
        assert!(matches!(system.prove_safety(), SafetyResult::NotProven { .. }));
    }

    #[test]
    fn guarded_transition_uses_weakest_enabled_value() {
        // state 1 is only reachable with counter >= 5, but its guarded edge
        // must still be checked at counter = 1 for soundness.
        let system = OneCounterSystem {
            states: 3,
            initial_state: 0,
            initial_counter: 1,
            transitions: vec![
                Transition { from: 0, to: 1, delta: 10, guard: Guard::Always },
                Transition { from: 1, to: 2, delta: -1, guard: Guard::Positive },
            ],
            bad: vec![],
        };
        match system.prove_safety() {
            SafetyResult::Proven { lower_bounds } => assert_eq!(lower_bounds, vec![1, 11, 10]),
            other => panic!("expected proof, got {other:?}"),
        }
    }
}
