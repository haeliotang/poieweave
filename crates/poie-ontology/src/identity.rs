// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: Apache-2.0
//! External issuer identity tokens bound to an asset, capability and validity
//! window. This is a research verifier, not a production KMS.
//!
//! This contract crate contains no cryptographic primitive. The host installs an
//! HMAC-SHA-256 implementation once per process with [`install_mac`]; it is
//! accepted only if it reproduces the RFC 4231 answers. Without one, signing and
//! verification return an error, so no token can authorize anything.
//! `poie_viability::mac::install_identity_mac` installs the standard one.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// HMAC-SHA-256 over `(key, message)`.
pub type MacSha256 = fn(&[u8], &[u8]) -> [u8; 32];

static MAC: OnceLock<MacSha256> = OnceLock::new();

/// `(key byte, key length, message, HMAC-SHA-256)` from RFC 4231, cases 1 and 6.
/// Case 6 uses a key longer than one block.
const KNOWN_ANSWERS: [(u8, usize, &str, &str); 2] = [
    (0x0b, 20, "Hi There", "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"),
    (
        0xaa,
        131,
        "Test Using Larger Than Block-Size Key - Hash Key First",
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
    ),
];

/// Install the process-wide MAC. An implementation that fails the RFC 4231
/// answers is refused. Once one is installed, later calls leave it in place.
pub fn install_mac(mac: MacSha256) -> Result<(), String> {
    for (byte, length, message, expected) in KNOWN_ANSWERS {
        if hex(&mac(&vec![byte; length], message.as_bytes())) != expected {
            return Err("MAC implementation fails the RFC 4231 known answers".into());
        }
    }
    MAC.get_or_init(|| mac);
    Ok(())
}

fn installed_mac() -> Result<MacSha256, String> {
    MAC.get().copied().ok_or_else(|| "no MAC implementation installed".to_string())
}

/// Compare two authenticators without stopping at the first difference. Only the
/// length, which is public, affects how much work is done.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference = std::hint::black_box(difference | (a ^ b));
    }
    difference == 0
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IdentityToken {
    pub issuer: String,
    pub asset: String,
    pub capability: String,
    pub issued_at_s: f64,
    pub valid_until_s: f64,
    pub nonce: String,
    pub signature: String,
}

impl IdentityToken {
    fn payload(&self) -> Vec<u8> {
        format!(
            "poie.identity-token/v1\x1f{}\x1f{}\x1f{}\x1f{:.6}\x1f{:.6}\x1f{}",
            self.issuer, self.asset, self.capability, self.issued_at_s, self.valid_until_s, self.nonce
        )
        .into_bytes()
    }

    pub fn sign(
        issuer: &str,
        key: &[u8],
        asset: &str,
        capability: &str,
        issued_at_s: f64,
        valid_until_s: f64,
        nonce: &str,
    ) -> Result<Self, String> {
        let mac = installed_mac()?;
        let mut token = IdentityToken {
            issuer: issuer.into(),
            asset: asset.into(),
            capability: capability.into(),
            issued_at_s,
            valid_until_s,
            nonce: nonce.into(),
            signature: String::new(),
        };
        token.signature = hex(&mac(key, &token.payload()));
        Ok(token)
    }
}

#[derive(Clone, Debug, Default)]
pub struct IdentityVerifier {
    issuer_keys: BTreeMap<String, Vec<u8>>,
    revoked_nonces: BTreeSet<String>,
    revoked_issuers: BTreeSet<String>,
}

impl IdentityVerifier {
    pub fn register_issuer(&mut self, issuer: &str, key: &[u8]) {
        self.issuer_keys.insert(issuer.to_string(), key.to_vec());
    }

    pub fn revoke_nonce(&mut self, nonce: &str) {
        self.revoked_nonces.insert(nonce.to_string());
    }

    pub fn revoke_issuer(&mut self, issuer: &str) {
        self.revoked_issuers.insert(issuer.to_string());
    }

    pub fn verify(&self, token: &IdentityToken, asset: &str, capability: &str, now_s: f64) -> Result<(), String> {
        if self.revoked_issuers.contains(&token.issuer) {
            return Err("issuer revoked".into());
        }
        let key = self.issuer_keys.get(&token.issuer).ok_or_else(|| "unknown issuer".to_string())?;
        let expected = hex(&installed_mac()?(key, &token.payload()));
        if !constant_time_eq(expected.as_bytes(), token.signature.as_bytes()) {
            return Err("signature mismatch".into());
        }
        if token.asset != asset || token.capability != capability {
            return Err("subject or capability mismatch".into());
        }
        if token.issued_at_s > now_s + 1e-9 {
            return Err("token issued in the future".into());
        }
        if token.valid_until_s + 1e-9 < now_s {
            return Err("token expired".into());
        }
        if self.revoked_nonces.contains(&token.nonce) {
            return Err("token nonce revoked".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // This crate has no MAC of its own, so nothing here can install a valid one.
    // Behaviour with a real MAC is tested in `poie_viability::mac`.

    #[test]
    fn without_a_mac_nothing_signs_or_verifies() {
        assert!(IdentityToken::sign("issuer-a", b"secret", "machine-1", "make", 0.0, 100.0, "n1").is_err());
        let mut verifier = IdentityVerifier::default();
        verifier.register_issuer("issuer-a", b"secret");
        let token = IdentityToken {
            issuer: "issuer-a".into(),
            asset: "machine-1".into(),
            capability: "make".into(),
            issued_at_s: 0.0,
            valid_until_s: 100.0,
            nonce: "n1".into(),
            signature: String::new(),
        };
        assert_eq!(verifier.verify(&token, "machine-1", "make", 50.0), Err("no MAC implementation installed".into()));
    }

    #[test]
    fn an_implementation_with_wrong_answers_is_refused() {
        assert!(install_mac(|_, _| [0u8; 32]).is_err());
        assert!(installed_mac().is_err());
    }

    #[test]
    fn comparison_covers_every_position_and_length() {
        let value = [0x5au8; 32];
        assert!(constant_time_eq(&value, &value));
        assert!(constant_time_eq(&[], &[]));
        for index in 0..32 {
            for bit in 0..8 {
                let mut other = value;
                other[index] ^= 1 << bit;
                assert!(!constant_time_eq(&value, &other));
            }
            assert!(!constant_time_eq(&value, &value[..index]));
            assert!(!constant_time_eq(&value[..index], &value));
        }
    }
}
