// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 6 slice: authenticated quorum certificates and equivocation detection
//! for a 3f+1 validator safety model. Votes are HMAC-SHA-256 authenticated over
//! `height:value`; a certificate requires `required` distinct valid validators.
//! This is a cryptographic safety model, not a networked consensus protocol.

use poie_viability::mac::{hmac_sha256, verify_hmac_sha256};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedVote {
    pub validator: String,
    pub height: u64,
    pub value: String,
    pub mac: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuorumCertificate {
    pub height: u64,
    pub value: String,
    pub votes: Vec<SignedVote>,
}

fn vote_message(height: u64, value: &str) -> String {
    format!("{height}:{value}")
}

pub fn sign_vote(validator: &str, key: &[u8], height: u64, value: &str) -> SignedVote {
    SignedVote {
        validator: validator.to_string(),
        height,
        value: value.to_string(),
        mac: hmac_sha256(key, vote_message(height, value).as_bytes()),
    }
}

pub fn verify_vote(vote: &SignedVote, key: &[u8]) -> bool {
    verify_hmac_sha256(key, vote_message(vote.height, &vote.value).as_bytes(), &vote.mac)
}

/// Verifies a certificate against a validator key map. Rejects duplicate
/// validator votes, unknown validators, invalid signatures, votes for another
/// height/value, and insufficient quorum size.
pub fn verify_quorum_certificate(
    certificate: &QuorumCertificate,
    keys: &BTreeMap<String, Vec<u8>>,
    required: usize,
) -> Result<(), String> {
    if required == 0 {
        return Err("required quorum must be positive".into());
    }
    if certificate.votes.len() < required {
        return Err(format!("quorum too small: {} < {required}", certificate.votes.len()));
    }
    let mut seen = BTreeSet::new();
    for vote in &certificate.votes {
        if vote.height != certificate.height || vote.value != certificate.value {
            return Err("vote does not match certificate height/value".into());
        }
        let key = keys.get(&vote.validator).ok_or_else(|| format!("unknown validator {}", vote.validator))?;
        if !verify_vote(vote, key) {
            return Err(format!("invalid signature from {}", vote.validator));
        }
        if !seen.insert(vote.validator.clone()) {
            return Err(format!("duplicate vote from {}", vote.validator));
        }
    }
    if seen.len() < required {
        return Err(format!("distinct quorum too small: {} < {required}", seen.len()));
    }
    Ok(())
}

pub fn certify_quorum(
    height: u64,
    value: &str,
    votes: Vec<SignedVote>,
    keys: &BTreeMap<String, Vec<u8>>,
    required: usize,
) -> Result<QuorumCertificate, String> {
    let certificate = QuorumCertificate { height, value: value.to_string(), votes };
    verify_quorum_certificate(&certificate, keys, required)?;
    Ok(certificate)
}

/// Returns, per (height, validator), the set of values the validator signed when
/// more than one distinct value was signed at the same height.
pub fn detect_equivocation(votes: &[SignedVote]) -> BTreeMap<(u64, String), BTreeSet<String>> {
    let mut by_signer: BTreeMap<(u64, String), BTreeSet<String>> = BTreeMap::new();
    for vote in votes {
        by_signer.entry((vote.height, vote.validator.clone())).or_default().insert(vote.value.clone());
    }
    by_signer.into_iter().filter(|(_, values)| values.len() > 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> BTreeMap<String, Vec<u8>> {
        BTreeMap::from([
            ("v1".to_string(), b"key-1".to_vec()),
            ("v2".to_string(), b"key-2".to_vec()),
            ("v3".to_string(), b"key-3".to_vec()),
            ("v4".to_string(), b"key-4".to_vec()),
        ])
    }

    fn quorum(value: &str, signers: &[&str]) -> Vec<SignedVote> {
        let keys = keys();
        signers
            .iter()
            .map(|signer| {
                let key = keys.get(*signer).cloned().unwrap_or_else(|| format!("key-{signer}").into_bytes());
                sign_vote(signer, &key, 7, value)
            })
            .collect()
    }

    #[test]
    fn quorum_certificate_requires_distinct_valid_signatures() {
        let keys = keys();
        let good = certify_quorum(7, "alpha", quorum("alpha", &["v1", "v2", "v3"]), &keys, 3).expect("certificate");
        assert!(verify_quorum_certificate(&good, &keys, 3).is_ok());
        let short = certify_quorum(7, "alpha", quorum("alpha", &["v1", "v2"]), &keys, 3);
        assert!(short.is_err());
        let duplicate = quorum("alpha", &["v1", "v1", "v2"]);
        assert!(certify_quorum(7, "alpha", duplicate, &keys, 3).is_err());
        let unknown = quorum("alpha", &["v1", "v2", "ghost"]);
        assert!(certify_quorum(7, "alpha", unknown, &keys, 3).is_err());
    }

    #[test]
    fn tampered_vote_or_certificate_value_is_rejected() {
        let keys = keys();
        let votes = quorum("alpha", &["v1", "v2", "v3"]);
        let mut wrong_value = votes.clone();
        wrong_value[0].value = "beta".into();
        assert!(certify_quorum(7, "alpha", wrong_value, &keys, 3).is_err());
        let mut bad_mac = votes.clone();
        bad_mac[2].mac[0] ^= 0xff;
        assert!(certify_quorum(7, "alpha", bad_mac, &keys, 3).is_err());
        let mut wrong_height = votes.clone();
        wrong_height[1].height = 8;
        assert!(certify_quorum(7, "alpha", wrong_height, &keys, 3).is_err());
    }

    #[test]
    fn conflicting_quorums_force_equivocation_in_3f_plus_1() {
        let keys = keys();
        let alpha = certify_quorum(7, "alpha", quorum("alpha", &["v1", "v2", "v3"]), &keys, 3).expect("alpha");
        let beta_votes = quorum("beta", &["v2", "v3", "v4"]);
        let beta = certify_quorum(7, "beta", beta_votes, &keys, 3).expect("beta");
        let mut all_votes = alpha.votes.clone();
        all_votes.extend(beta.votes.clone());
        let equivocation = detect_equivocation(&all_votes);
        assert_eq!(equivocation.len(), 2, "intersection v2/v3 must show double-signing");
        assert!(equivocation.get(&(7, "v2".to_string())).is_some_and(|values| values.len() == 2));
        assert!(equivocation.get(&(7, "v3".to_string())).is_some_and(|values| values.len() == 2));
        // With n=4, f=1, two quorums of 3 always intersect in at least 2 members.
        let sets: Vec<BTreeSet<usize>> = (0..4)
            .flat_map(|a| (a + 1..4).flat_map(move |b| (b + 1..4).map(move |c| BTreeSet::from([a, b, c]))))
            .collect();
        for left in &sets {
            for right in &sets {
                assert!(left.intersection(right).count() >= 2);
            }
        }
    }

    #[test]
    fn honest_single_value_signing_has_no_equivocation() {
        let votes = quorum("alpha", &["v1", "v2", "v3", "v4"]);
        assert!(detect_equivocation(&votes).is_empty());
    }
}
