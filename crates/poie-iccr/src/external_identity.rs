// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 2 slice: external issuer identity tokens bound to an asset, capability
//! and validity window. Uses a self-contained HMAC-SHA-256 implementation for
//! offline verification; this is a research verifier, not a production KMS.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
    0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
    0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
    0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
    0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
    0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut message = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in message.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (index, word) in w.iter_mut().take(16).enumerate() {
            *word = u32::from_be_bytes([
                chunk[index * 4],
                chunk[index * 4 + 1],
                chunk[index * 4 + 2],
                chunk[index * 4 + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = w[index - 15].rotate_right(7) ^ w[index - 15].rotate_right(18) ^ (w[index - 15] >> 3);
            let s1 = w[index - 2].rotate_right(17) ^ w[index - 2].rotate_right(19) ^ (w[index - 2] >> 10);
            w[index] = w[index - 16].wrapping_add(s0).wrapping_add(w[index - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for index in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let temp1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[index]).wrapping_add(w[index]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let temp2 = s0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(temp1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = temp1.wrapping_add(temp2);
        }
        for (slot, value) in h.iter_mut().zip(v) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut out = [0u8; 32];
    for (index, word) in h.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = block.iter().map(|byte| byte ^ 0x36).collect();
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);
    let mut outer: Vec<u8> = block.iter().map(|byte| byte ^ 0x5c).collect();
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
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
    ) -> Self {
        let mut token = IdentityToken {
            issuer: issuer.into(),
            asset: asset.into(),
            capability: capability.into(),
            issued_at_s,
            valid_until_s,
            nonce: nonce.into(),
            signature: String::new(),
        };
        token.signature = hex(&hmac_sha256(key, &token.payload()));
        token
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
        let expected = hex(&hmac_sha256(key, &token.payload()));
        if expected != token.signature {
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

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn hmac_known_vector() {
        assert_eq!(
            hex(&hmac_sha256(b"key", b"The quick brown fox jumps over the lazy dog")),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    #[test]
    fn valid_token_verifies_and_tamper_fails() {
        let mut verifier = IdentityVerifier::default();
        verifier.register_issuer("issuer-a", b"secret");
        let token = IdentityToken::sign("issuer-a", b"secret", "machine-1", "make", 0.0, 100.0, "n1");
        assert!(verifier.verify(&token, "machine-1", "make", 50.0).is_ok());
        let mut tampered = token.clone();
        tampered.capability = "stamp".into();
        assert_eq!(verifier.verify(&tampered, "machine-1", "stamp", 50.0), Err("signature mismatch".into()));
    }

    #[test]
    fn expired_and_unknown_issuer_are_rejected() {
        let mut verifier = IdentityVerifier::default();
        verifier.register_issuer("issuer-a", b"secret");
        let token = IdentityToken::sign("issuer-a", b"secret", "machine-1", "make", 0.0, 100.0, "n1");
        assert_eq!(verifier.verify(&token, "machine-1", "make", 101.0), Err("token expired".into()));
        let unknown = IdentityToken::sign("issuer-x", b"secret", "machine-1", "make", 0.0, 100.0, "n2");
        assert_eq!(verifier.verify(&unknown, "machine-1", "make", 50.0), Err("unknown issuer".into()));
    }

    #[test]
    fn revoked_issuer_and_nonce_are_rejected() {
        let mut verifier = IdentityVerifier::default();
        verifier.register_issuer("issuer-a", b"secret");
        let token = IdentityToken::sign("issuer-a", b"secret", "machine-1", "make", 0.0, 100.0, "n1");
        verifier.revoke_nonce("n1");
        assert_eq!(verifier.verify(&token, "machine-1", "make", 50.0), Err("token nonce revoked".into()));
        let mut second = IdentityVerifier::default();
        second.register_issuer("issuer-a", b"secret");
        second.revoke_issuer("issuer-a");
        assert_eq!(second.verify(&token, "machine-1", "make", 50.0), Err("issuer revoked".into()));
    }
}
