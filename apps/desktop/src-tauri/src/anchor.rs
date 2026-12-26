// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Local audit anchor: HMAC the current audit chain head with a random key kept
//! in the platform secret store. This is device-local anchoring, not a
//! third-party timestamp; it detects modification of the chain after anchoring.

use ring::hmac;

use crate::db::Db;
use crate::secrets::SecretStore;

pub const ANCHOR_SERVICE: &str = "com.poieweave.audit-anchor";
pub const ANCHOR_ACCOUNT: &str = "hmac-key";

fn hmac_sha256(key: &[u8], message: &[u8]) -> String {
    hex::encode(hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), message))
}

/// `ring` compares in constant time and rejects truncated authenticators.
fn hmac_matches(key: &[u8], message: &[u8], stored_hex: &str) -> bool {
    hex::decode(stored_hex)
        .is_ok_and(|stored| hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, key), message, &stored).is_ok())
}

fn anchor_key(secrets: &dyn SecretStore) -> Result<Vec<u8>, String> {
    if let Some(stored) = secrets.get(ANCHOR_SERVICE, ANCHOR_ACCOUNT)? {
        return hex::decode(stored).map_err(|error| format!("anchor key decode: {error}"));
    }
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|error| format!("anchor key random: {error}"))?;
    secrets.set(ANCHOR_SERVICE, ANCHOR_ACCOUNT, &hex::encode(bytes))?;
    Ok(bytes.to_vec())
}

pub fn anchor_current(db: &Db, secrets: &dyn SecretStore) -> Result<(u64, String, String), String> {
    let (count, head) = db.audit_chain()?;
    let Some(head) = head else { return Err("audit_chain_empty".into()) };
    let key = anchor_key(secrets)?;
    let message = format!("{count}|{head}");
    let hmac = hmac_sha256(&key, message.as_bytes());
    db.save_audit_anchor(count, &head, &hmac, crate::auth::now_ms())?;
    Ok((count, head, hmac))
}

pub fn verify_current(db: &Db, secrets: &dyn SecretStore) -> Result<bool, String> {
    let Some((count, head, expected)) = db.latest_audit_anchor()? else { return Ok(false) };
    let key = anchor_key(secrets)?;
    if !hmac_matches(&key, format!("{count}|{head}").as_bytes(), &expected) {
        return Ok(false);
    }
    // The chain hash has no key, so a consistent chain proves nothing by itself:
    // it must also still contain the anchored head at the anchored position.
    Ok(db.verify_audit_chain()?.is_none() && db.audit_hash_at(count)?.as_deref() == Some(head.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::SecretStore;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    struct MemorySecrets(Mutex<BTreeMap<String, String>>);
    impl SecretStore for MemorySecrets {
        fn set(&self, service: &str, account: &str, value: &str) -> Result<(), String> {
            self.0.lock().unwrap().insert(format!("{service}:{account}"), value.into());
            Ok(())
        }
        fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
            Ok(self.0.lock().unwrap().get(&format!("{service}:{account}")).cloned())
        }
        fn delete(&self, service: &str, account: &str) -> Result<(), String> {
            self.0.lock().unwrap().remove(&format!("{service}:{account}"));
            Ok(())
        }
    }

    #[test]
    fn hmac_known_vector() {
        assert_eq!(
            hmac_sha256(b"key", b"The quick brown fox jumps over the lazy dog"),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    #[test]
    fn stored_anchor_must_match_exactly() {
        let good = hmac_sha256(b"key", b"3|head");
        assert!(hmac_matches(b"key", b"3|head", &good));
        assert!(!hmac_matches(b"other", b"3|head", &good));
        assert!(!hmac_matches(b"key", b"4|head", &good));
        for stored in ["", "not hex", &good[..62], &good[..63], &format!("{good}00")] {
            assert!(!hmac_matches(b"key", b"3|head", stored), "{stored}");
        }
    }

    #[test]
    fn anchor_roundtrip_and_tamper_detection() {
        let db = Db::open_in_memory().unwrap();
        db.append_audit(1, "Ada", "one", "first").unwrap();
        db.append_audit(2, "Ada", "two", "second").unwrap();
        let secrets = MemorySecrets(Mutex::new(BTreeMap::new()));
        let (count, head, _) = anchor_current(&db, &secrets).unwrap();
        assert!(count > 0 && head.len() == 64);
        assert!(verify_current(&db, &secrets).unwrap());
        db.connection.execute("UPDATE audit SET detail='tampered' WHERE id=1", []).unwrap();
        assert!(!verify_current(&db, &secrets).unwrap());
    }

    /// Someone who can write the database can rewrite history and recompute a
    /// consistent chain. Only the anchored head reveals that.
    #[test]
    fn rewriting_the_whole_chain_after_anchoring_is_detected() {
        let db = Db::open_in_memory().unwrap();
        db.append_audit(1, "Ada", "one", "first").unwrap();
        db.append_audit(2, "Ada", "two", "second").unwrap();
        let secrets = MemorySecrets(Mutex::new(BTreeMap::new()));
        anchor_current(&db, &secrets).unwrap();
        db.append_audit(3, "Ada", "three", "after the anchor").unwrap();
        assert!(verify_current(&db, &secrets).unwrap(), "entries added later do not invalidate the anchor");

        db.connection.execute("DELETE FROM audit", []).unwrap();
        db.append_audit(1, "Ada", "one", "forged").unwrap();
        db.append_audit(2, "Ada", "two", "second").unwrap();
        db.append_audit(3, "Ada", "three", "after the anchor").unwrap();
        assert_eq!(db.verify_audit_chain().unwrap(), None, "the forged chain is self-consistent");
        assert!(!verify_current(&db, &secrets).unwrap());

        db.connection.execute("DELETE FROM audit", []).unwrap();
        assert!(!verify_current(&db, &secrets).unwrap(), "removing the anchored entries is detected");
    }

    #[test]
    fn unreadable_key_is_reported_and_never_replaced() {
        struct Unreadable;
        impl SecretStore for Unreadable {
            fn set(&self, _: &str, _: &str, _: &str) -> Result<(), String> {
                panic!("the existing key would be overwritten")
            }
            fn get(&self, _: &str, _: &str) -> Result<Option<String>, String> {
                Err("locked".into())
            }
            fn delete(&self, _: &str, _: &str) -> Result<(), String> {
                Ok(())
            }
        }
        let db = Db::open_in_memory().unwrap();
        db.append_audit(1, "Ada", "one", "first").unwrap();
        assert!(anchor_current(&db, &Unreadable).is_err());
        anchor_current(&db, &MemorySecrets(Mutex::new(BTreeMap::new()))).unwrap();
        assert!(verify_current(&db, &Unreadable).is_err());
    }
}
