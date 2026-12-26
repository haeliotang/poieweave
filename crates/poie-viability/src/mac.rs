// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! HMAC-SHA-256 for identity tokens and quorum votes.
//!
//! The hash is the RustCrypto `sha2` crate. The HMAC construction (RFC 2104) is
//! written out here because the `hmac` crate would change the root `Cargo.lock`,
//! which the frozen v57 certificates pin by hash. See exception EX-1 in
//! `security/CRYPTO-AUDIT.md`.

use poie_ontology::identity::{constant_time_eq, install_mac};
use sha2::{Digest, Sha256};

const BLOCK: usize = 64;

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; BLOCK];
    if key.len() > BLOCK {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let inner = Sha256::new().chain_update(block.map(|byte| byte ^ 0x36)).chain_update(message).finalize();
    Sha256::new().chain_update(block.map(|byte| byte ^ 0x5c)).chain_update(inner).finalize().into()
}

/// Check an authenticator without an early exit. Truncated ones are rejected.
pub fn verify_hmac_sha256(key: &[u8], message: &[u8], authenticator: &[u8]) -> bool {
    constant_time_eq(&hmac_sha256(key, message), authenticator)
}

/// Make identity tokens usable in this process. Until this is called, every
/// token is refused.
pub fn install_identity_mac() -> Result<(), String> {
    install_mac(hmac_sha256)
}

#[cfg(test)]
mod tests {
    use super::*;
    use poie_ontology::identity::{IdentityToken, IdentityVerifier};

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn hmac_known_vector() {
        assert_eq!(
            hex(&hmac_sha256(b"key", b"The quick brown fox jumps over the lazy dog")),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    /// 1,310 key and message lengths around the block boundaries. The expected
    /// digest of all outputs was computed with Python's `hmac` module.
    #[test]
    fn hmac_matches_an_independent_implementation_across_lengths() {
        let mut all = Sha256::new();
        for key_length in 0..131usize {
            let key: Vec<u8> = (0..key_length).map(|index| (index * 7 + key_length) as u8).collect();
            for length in [0usize, 1, 55, 56, 63, 64, 65, 119, 120, 200] {
                let message: Vec<u8> = (0..length).map(|index| (index * 13 + length) as u8).collect();
                all.update(hmac_sha256(&key, &message));
            }
        }
        assert_eq!(hex(&all.finalize()), "812d0de89f46ab02f0877f3093529f3b85472e3c5b3a9108f7429b0cc8e201a3");
    }

    #[test]
    fn verification_rejects_wrong_key_tampering_and_truncation() {
        let good = hmac_sha256(b"key", b"message");
        assert!(verify_hmac_sha256(b"key", b"message", &good));
        assert!(!verify_hmac_sha256(b"other", b"message", &good));
        assert!(!verify_hmac_sha256(b"key", b"messagf", &good));
        for length in 0..32 {
            assert!(!verify_hmac_sha256(b"key", b"message", &good[..length]));
        }
    }

    #[test]
    fn valid_token_verifies_and_tamper_fails() {
        install_identity_mac().expect("install");
        let mut verifier = IdentityVerifier::default();
        verifier.register_issuer("issuer-a", b"secret");
        let token = IdentityToken::sign("issuer-a", b"secret", "machine-1", "make", 0.0, 100.0, "n1").expect("sign");
        assert!(verifier.verify(&token, "machine-1", "make", 50.0).is_ok());
        let mut tampered = token.clone();
        tampered.capability = "stamp".into();
        assert_eq!(verifier.verify(&tampered, "machine-1", "stamp", 50.0), Err("signature mismatch".into()));
    }

    #[test]
    fn expired_and_unknown_issuer_are_rejected() {
        install_identity_mac().expect("install");
        let mut verifier = IdentityVerifier::default();
        verifier.register_issuer("issuer-a", b"secret");
        let token = IdentityToken::sign("issuer-a", b"secret", "machine-1", "make", 0.0, 100.0, "n1").expect("sign");
        assert_eq!(verifier.verify(&token, "machine-1", "make", 101.0), Err("token expired".into()));
        let unknown = IdentityToken::sign("issuer-x", b"secret", "machine-1", "make", 0.0, 100.0, "n2").expect("sign");
        assert_eq!(verifier.verify(&unknown, "machine-1", "make", 50.0), Err("unknown issuer".into()));
    }

    #[test]
    fn revoked_issuer_and_nonce_are_rejected() {
        install_identity_mac().expect("install");
        let mut verifier = IdentityVerifier::default();
        verifier.register_issuer("issuer-a", b"secret");
        let token = IdentityToken::sign("issuer-a", b"secret", "machine-1", "make", 0.0, 100.0, "n1").expect("sign");
        verifier.revoke_nonce("n1");
        assert_eq!(verifier.verify(&token, "machine-1", "make", 50.0), Err("token nonce revoked".into()));
        let mut second = IdentityVerifier::default();
        second.register_issuer("issuer-a", b"secret");
        second.revoke_issuer("issuer-a");
        assert_eq!(second.verify(&token, "machine-1", "make", 50.0), Err("issuer revoked".into()));
    }
}
