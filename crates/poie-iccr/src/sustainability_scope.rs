// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5 slice: strict classification of sustainability evidence scope.
//!
//! Finite-horizon success, bounded-state-space results and a specific
//! infinite-state subclass are distinct claims; a general proof is only
//! supported by an explicit non-empty proof certificate.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ScopeLevel {
    FiniteHorizon,
    BoundedStateSpace,
    InfiniteSubclass,
    General,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SustainabilityEvidence {
    pub finite_steps: Option<u64>,
    pub finite_survived: bool,
    pub bounded_region_nonempty: Option<bool>,
    pub inductive_subclass_domain: Option<bool>,
    pub general_proof_certificate: Option<String>,
}

pub fn supported_scopes(evidence: &SustainabilityEvidence) -> BTreeSet<ScopeLevel> {
    let mut scopes = BTreeSet::new();
    if evidence.finite_steps.is_some() && evidence.finite_survived {
        scopes.insert(ScopeLevel::FiniteHorizon);
    }
    if evidence.bounded_region_nonempty == Some(true) {
        scopes.insert(ScopeLevel::BoundedStateSpace);
    }
    if evidence.inductive_subclass_domain == Some(true) {
        scopes.insert(ScopeLevel::InfiniteSubclass);
    }
    if evidence.general_proof_certificate.as_deref().map(|certificate| !certificate.trim().is_empty()).unwrap_or(false)
    {
        scopes.insert(ScopeLevel::General);
    }
    scopes
}

/// Fixed claim wording per scope; callers must not upgrade a lower scope.
pub fn claim_text(scope: ScopeLevel) -> &'static str {
    match scope {
        ScopeLevel::FiniteHorizon => "finite-horizon success (bounded steps only)",
        ScopeLevel::BoundedStateSpace => "sustainable region within the declared bounded state space",
        ScopeLevel::InfiniteSubclass => "inductive invariant for the declared infinite-state subclass",
        ScopeLevel::General => "general sustainability proof (requires explicit certificate)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finite_horizon_does_not_upgrade_scope() {
        let evidence =
            SustainabilityEvidence { finite_steps: Some(10_000), finite_survived: true, ..Default::default() };
        let scopes = supported_scopes(&evidence);
        assert_eq!(scopes, BTreeSet::from([ScopeLevel::FiniteHorizon]));
        assert!(!scopes.contains(&ScopeLevel::General));
    }

    #[test]
    fn bounded_region_is_reported_separately() {
        let evidence = SustainabilityEvidence { bounded_region_nonempty: Some(true), ..Default::default() };
        let scopes = supported_scopes(&evidence);
        assert!(scopes.contains(&ScopeLevel::BoundedStateSpace));
        assert!(!scopes.contains(&ScopeLevel::General));
    }

    #[test]
    fn inductive_subclass_is_reported_separately() {
        let evidence = SustainabilityEvidence { inductive_subclass_domain: Some(true), ..Default::default() };
        let scopes = supported_scopes(&evidence);
        assert!(scopes.contains(&ScopeLevel::InfiniteSubclass));
        assert!(!scopes.contains(&ScopeLevel::General));
    }

    #[test]
    fn general_requires_an_explicit_certificate() {
        let without = SustainabilityEvidence { general_proof_certificate: None, ..Default::default() };
        assert!(!supported_scopes(&without).contains(&ScopeLevel::General));
        let with = SustainabilityEvidence { general_proof_certificate: Some("proof-1".into()), ..Default::default() };
        assert!(supported_scopes(&with).contains(&ScopeLevel::General));
    }
}
