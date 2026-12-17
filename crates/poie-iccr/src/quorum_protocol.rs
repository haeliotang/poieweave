// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 6 slice: two-phase quorum lock protocol safety model. A leader first
//! collects promises; if a quorum acks, it adopts the highest-ballot accepted
//! value among them (or its proposal) and asks for accepts. Acceptors reject
//! lower ballots and reject values conflicting with an already accepted value,
//! so a later leader cannot commit a different value.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptedValue {
    pub height: u64,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acceptor {
    pub id: String,
    pub promised_height: Option<u64>,
    pub accepted: Option<AcceptedValue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromiseAck {
    pub acceptor: String,
    pub accepted: Option<AcceptedValue>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommitOutcome {
    Committed { height: u64, value: String, accepts: usize, adoptions: usize },
    NoQuorum { promises: usize, accepts: usize },
}

impl Acceptor {
    pub fn new(id: &str) -> Self {
        Acceptor { id: id.to_string(), promised_height: None, accepted: None }
    }

    pub fn promise(&mut self, height: u64) -> Option<PromiseAck> {
        if self.promised_height.is_some_and(|promised| height < promised) {
            return None;
        }
        self.promised_height = Some(height);
        Some(PromiseAck { acceptor: self.id.clone(), accepted: self.accepted.clone() })
    }

    pub fn accept(&mut self, height: u64, value: &str) -> bool {
        if self.promised_height.is_some_and(|promised| height < promised) {
            return false;
        }
        if let Some(accepted) = &self.accepted {
            if accepted.value != value {
                return false;
            }
        }
        self.promised_height = Some(height);
        self.accepted = Some(AcceptedValue { height, value: value.to_string() });
        true
    }
}

/// Leader attempt: phase 1 promises from `acceptors`, choose the highest already
/// accepted value (ties keep the first by acceptor order), phase 2 accepts.
/// Only acceptors currently reachable should be passed by the caller.
pub fn run_leader(acceptors: &mut [Acceptor], quorum: usize, height: u64, proposed: &str) -> CommitOutcome {
    if quorum == 0 || acceptors.len() < quorum {
        return CommitOutcome::NoQuorum { promises: 0, accepts: 0 };
    }
    let mut acks = Vec::new();
    for acceptor in acceptors.iter_mut() {
        if let Some(ack) = acceptor.promise(height) {
            acks.push(ack);
        }
    }
    if acks.len() < quorum {
        return CommitOutcome::NoQuorum { promises: acks.len(), accepts: 0 };
    }
    let mut chosen: Option<AcceptedValue> = None;
    for ack in &acks {
        if let Some(accepted) = &ack.accepted {
            if chosen.as_ref().is_none_or(|current| accepted.height > current.height) {
                chosen = Some(accepted.clone());
            }
        }
    }
    let (value, adoptions) = match chosen {
        Some(accepted) => (accepted.value, acks.iter().filter(|ack| ack.accepted.is_some()).count()),
        None => (proposed.to_string(), 0),
    };
    let mut accepts = 0usize;
    for acceptor in acceptors.iter_mut() {
        if acceptor.accept(height, &value) {
            accepts += 1;
        }
    }
    if accepts >= quorum {
        CommitOutcome::Committed { height, value, accepts, adoptions }
    } else {
        CommitOutcome::NoQuorum { promises: acks.len(), accepts }
    }
}

/// Set of values that could have been committed by any quorum; used to check
/// that at most one value is ever committed at a height in a scenario.
pub fn committed_values(outcomes: &[CommitOutcome]) -> BTreeSet<String> {
    outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            CommitOutcome::Committed { value, .. } => Some(value.clone()),
            CommitOutcome::NoQuorum { .. } => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acceptors() -> Vec<Acceptor> {
        (0..4).map(|index| Acceptor::new(&format!("a{index}"))).collect()
    }

    #[test]
    fn normal_two_phase_commit() {
        let mut nodes = acceptors();
        let outcome = run_leader(&mut nodes, 3, 1, "alpha");
        assert!(
            matches!(&outcome, CommitOutcome::Committed { value, accepts: 4, adoptions: 0, .. } if value == "alpha")
        );
        assert_eq!(committed_values(&[outcome]), BTreeSet::from(["alpha".to_string()]));
    }

    #[test]
    fn one_offline_acceptor_still_reaches_quorum() {
        let mut nodes = acceptors();
        nodes.remove(3);
        let outcome = run_leader(&mut nodes, 3, 1, "alpha");
        assert!(matches!(outcome, CommitOutcome::Committed { accepts: 3, .. }));
    }

    #[test]
    fn minority_partition_cannot_commit() {
        let mut nodes = acceptors();
        nodes.truncate(2);
        let outcome = run_leader(&mut nodes, 3, 1, "alpha");
        assert!(matches!(outcome, CommitOutcome::NoQuorum { promises: 0, accepts: 0 }));
    }

    #[test]
    fn higher_ballot_leader_must_adopt_intersection_value() {
        let mut nodes = acceptors();
        let first = run_leader(&mut nodes, 3, 1, "alpha");
        assert!(matches!(&first, CommitOutcome::Committed { .. }));
        // A higher-ballot leader proposes beta; promise replies expose alpha and
        // the leader adopts it. Forced beta cannot be accepted by the locked
        // intersection.
        let second = run_leader(&mut nodes, 3, 2, "beta");
        match &second {
            CommitOutcome::Committed { value, adoptions, .. } => {
                assert_eq!(value, "alpha");
                assert!(*adoptions >= 3, "intersection must have accepted alpha");
            }
            other => panic!("expected adoption commit, got {other:?}"),
        }
        let committed = committed_values(&[first, second]);
        assert_eq!(committed, BTreeSet::from(["alpha".to_string()]));
    }

    #[test]
    fn lower_ballot_is_rejected_and_conflicting_accept_is_locked() {
        let mut node = Acceptor::new("a");
        assert!(node.promise(5).is_some());
        assert!(node.promise(4).is_none(), "lower ballot promise rejected");
        assert!(node.accept(5, "alpha"));
        assert!(!node.accept(6, "beta"), "conflicting accepted value cannot be overwritten");
        assert!(node.accept(6, "alpha"), "same value at higher ballot allowed");
        assert!(node.promise(5).is_none());
    }
}
