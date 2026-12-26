// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

//! API-key storage.
//!
//! The API key is never written to SQLite. Production uses the platform
//! credential store:
//!
//! - macOS: the default Keychain through the Security framework;
//! - Windows: Credential Manager through `advapi32` (`CredWriteW`/`CredReadW`);
//! - Linux: Secret Service through the `secret-tool` helper (GNOME Keyring /
//!   KWallet providers).
//!
//! A failed read is an error, never "no such secret": callers generate and store
//! a new key when a secret does not exist, which would replace the old one.
//!
//! `POIEWEAVE_INFERENCE_API_KEY` is a read-only headless override of the inference
//! key alone; the audit-anchor and replay keys never come from it. Tests inject
//! an in-memory store, so no developer keychain is touched by `cargo test`.

use crate::inference::{SECRET_ACCOUNT, SECRET_SERVICE};

pub trait SecretStore: Send + Sync {
    fn set(&self, service: &str, account: &str, value: &str) -> Result<(), String>;
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String>;
    fn delete(&self, service: &str, account: &str) -> Result<(), String>;
}

pub struct SystemSecretStore;

/// The environment value, if it is set and `service`/`account` is the inference key.
fn override_for(service: &str, account: &str, environment: Option<String>) -> Option<String> {
    environment.filter(|value| !value.is_empty() && service == SECRET_SERVICE && account == SECRET_ACCOUNT)
}

fn env_override(service: &str, account: &str) -> Option<String> {
    override_for(service, account, std::env::var("POIEWEAVE_INFERENCE_API_KEY").ok())
}

impl SecretStore for SystemSecretStore {
    fn set(&self, service: &str, account: &str, value: &str) -> Result<(), String> {
        if env_override(service, account).is_some() {
            return Err("inference key is managed by POIEWEAVE_INFERENCE_API_KEY".into());
        }
        platform_set(service, account, value)
    }

    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        if let Some(value) = env_override(service, account) {
            return Ok(Some(value));
        }
        platform_get(service, account)
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), String> {
        if env_override(service, account).is_some() {
            return Err("inference key is managed by POIEWEAVE_INFERENCE_API_KEY".into());
        }
        platform_delete(service, account)
    }
}

// ── macOS ────────────────────────────────────────────────────────────────

#[cfg(target_os = "macos")]
mod macos_store {
    use security_framework::base::Error;
    use security_framework::os::macos::keychain::SecKeychain;

    const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;

    fn describe(error: Error) -> String {
        format!("macOS Keychain: {error}")
    }

    pub fn default_keychain() -> Result<SecKeychain, String> {
        SecKeychain::default().map_err(describe)
    }

    pub fn set(keychain: &SecKeychain, service: &str, account: &str, value: &str) -> Result<(), String> {
        keychain.set_generic_password(service, account, value.as_bytes()).map_err(describe)
    }

    pub fn get(keychain: &SecKeychain, service: &str, account: &str) -> Result<Option<String>, String> {
        match keychain.find_generic_password(service, account) {
            Ok((value, _)) => String::from_utf8(value.to_vec())
                .map(Some)
                .map_err(|_| "macOS Keychain: stored secret is not UTF-8".to_string()),
            Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => Ok(None),
            Err(error) => Err(describe(error)),
        }
    }

    pub fn delete(keychain: &SecKeychain, service: &str, account: &str) -> Result<(), String> {
        match keychain.find_generic_password(service, account) {
            Ok((_, item)) => item.delete(),
            Err(error) if error.code() == ERR_SEC_ITEM_NOT_FOUND => return Ok(()),
            Err(error) => return Err(describe(error)),
        }
        // `delete` does not report failure, so look again.
        match get(keychain, service, account)? {
            None => Ok(()),
            Some(_) => Err("macOS Keychain: the secret could not be deleted".into()),
        }
    }
}

#[cfg(target_os = "macos")]
fn platform_set(service: &str, account: &str, value: &str) -> Result<(), String> {
    macos_store::set(&macos_store::default_keychain()?, service, account, value)
}

#[cfg(target_os = "macos")]
fn platform_get(service: &str, account: &str) -> Result<Option<String>, String> {
    macos_store::get(&macos_store::default_keychain()?, service, account)
}

#[cfg(target_os = "macos")]
fn platform_delete(service: &str, account: &str) -> Result<(), String> {
    macos_store::delete(&macos_store::default_keychain()?, service, account)
}

// ── Windows ──────────────────────────────────────────────────────────────

#[cfg(target_os = "windows")]
mod windows_store {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct CredentialW {
        flags: u32,
        kind: u32,
        target_name: *mut u16,
        comment: *mut u16,
        last_written: FileTime,
        credential_blob_size: u32,
        credential_blob: *mut u8,
        persist: u32,
        attribute_count: u32,
        attributes: *mut c_void,
        target_alias: *mut u16,
        username: *mut u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
        fn CredReadW(target: *const u16, kind: u32, flags: u32, credential: *mut *mut CredentialW) -> i32;
        fn CredDeleteW(target: *const u16, kind: u32, flags: u32) -> i32;
        fn CredFree(buffer: *mut c_void);
    }

    const CRED_TYPE_GENERIC: u32 = 1;
    const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;
    const ERROR_NOT_FOUND: i32 = 1168;

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn target(service: &str, account: &str) -> String {
        format!("{service}:{account}")
    }

    pub fn set(service: &str, account: &str, value: &str) -> Result<(), String> {
        let mut target_name = wide(&target(service, account));
        let mut username = wide(account);
        let mut blob = value.as_bytes().to_vec();
        let credential = CredentialW {
            flags: 0,
            kind: CRED_TYPE_GENERIC,
            target_name: target_name.as_mut_ptr(),
            comment: null_mut(),
            last_written: FileTime { low: 0, high: 0 },
            credential_blob_size: blob.len() as u32,
            credential_blob: blob.as_mut_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: null_mut(),
            target_alias: null_mut(),
            username: username.as_mut_ptr(),
        };
        let ok = unsafe { CredWriteW(&credential, 0) };
        if ok != 0 {
            Ok(())
        } else {
            Err(format!("Windows Credential Manager: {}", std::io::Error::last_os_error()))
        }
    }

    pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
        let target_name = wide(&target(service, account));
        let mut credential: *mut CredentialW = null_mut();
        let ok = unsafe { CredReadW(target_name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) };
        if ok == 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_NOT_FOUND) {
                return Ok(None);
            }
            return Err(format!("Windows Credential Manager: {error}"));
        }
        if credential.is_null() {
            return Ok(None);
        }
        let result = unsafe {
            let credential = &*credential;
            let bytes =
                std::slice::from_raw_parts(credential.credential_blob, credential.credential_blob_size as usize);
            let value = String::from_utf8(bytes.to_vec()).map_err(|error| format!("stored key is not UTF-8: {error}"));
            CredFree(credential as *const CredentialW as *mut c_void);
            value.map(Some)
        };
        result
    }

    pub fn delete(service: &str, account: &str) -> Result<(), String> {
        let target_name = wide(&target(service, account));
        let ok = unsafe { CredDeleteW(target_name.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok != 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_NOT_FOUND) {
            Ok(())
        } else {
            Err(format!("Windows Credential Manager: {error}"))
        }
    }
}

#[cfg(target_os = "windows")]
fn platform_set(service: &str, account: &str, value: &str) -> Result<(), String> {
    windows_store::set(service, account, value)
}

#[cfg(target_os = "windows")]
fn platform_get(service: &str, account: &str) -> Result<Option<String>, String> {
    windows_store::get(service, account)
}

#[cfg(target_os = "windows")]
fn platform_delete(service: &str, account: &str) -> Result<(), String> {
    windows_store::delete(service, account)
}

// ── Linux ────────────────────────────────────────────────────────────────

#[cfg(target_os = "linux")]
fn secret_tool(args: &[&str], stdin: Option<&str>) -> Result<std::process::Output, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut command = Command::new("secret-tool");
    command.args(args);
    if let Some(input) = stdin {
        command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| {
            format!("Secret Service helper `secret-tool` is unavailable ({error}); install libsecret-tools")
        })?;
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(input.as_bytes()).map_err(|error| format!("secret-tool stdin: {error}"))?;
        }
        return child.wait_with_output().map_err(|error| format!("secret-tool: {error}"));
    }
    command.output().map_err(|error| {
        format!("Secret Service helper `secret-tool` is unavailable ({error}); install libsecret-tools")
    })
}

#[cfg(target_os = "linux")]
fn platform_set(service: &str, account: &str, value: &str) -> Result<(), String> {
    let output = secret_tool(
        &["store", "--label=Poieweave inference key", "service", service, "account", account],
        Some(value),
    )?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("Secret Service refused the API key: {}", String::from_utf8_lossy(&output.stderr).trim()))
    }
}

/// `secret-tool lookup` exits with 1 both when there is no such secret and when
/// the lookup fails. Only a failure writes a message.
#[cfg(any(target_os = "linux", test))]
fn lookup_result(success: bool, stdout: &[u8], stderr: &[u8]) -> Result<Option<String>, String> {
    let message = String::from_utf8_lossy(stderr).trim().to_string();
    if !success && !message.is_empty() {
        return Err(format!("Secret Service: {message}"));
    }
    let value = String::from_utf8_lossy(stdout).trim().to_string();
    match (success, value.is_empty()) {
        (true, false) => Ok(Some(value)),
        (true, true) => Err("Secret Service: the stored secret is empty".into()),
        (false, _) => Ok(None),
    }
}

#[cfg(target_os = "linux")]
fn platform_get(service: &str, account: &str) -> Result<Option<String>, String> {
    let output = secret_tool(&["lookup", "service", service, "account", account], None)?;
    lookup_result(output.status.success(), &output.stdout, &output.stderr)
}

#[cfg(target_os = "linux")]
fn platform_delete(service: &str, account: &str) -> Result<(), String> {
    let output = secret_tool(&["clear", "service", service, "account", account], None)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

// ── fallback ─────────────────────────────────────────────────────────────

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn platform_set(_service: &str, _account: &str, _value: &str) -> Result<(), String> {
    Err("no native credential store on this platform".into())
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn platform_get(_service: &str, _account: &str) -> Result<Option<String>, String> {
    Ok(None)
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn platform_delete(_service: &str, _account: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
pub struct MemorySecretStore {
    values: std::sync::Mutex<std::collections::BTreeMap<(String, String), String>>,
}

#[cfg(test)]
impl MemorySecretStore {
    pub fn new() -> MemorySecretStore {
        MemorySecretStore { values: std::sync::Mutex::new(std::collections::BTreeMap::new()) }
    }
}

#[cfg(test)]
impl SecretStore for MemorySecretStore {
    fn set(&self, service: &str, account: &str, value: &str) -> Result<(), String> {
        self.values.lock().unwrap().insert((service.to_string(), account.to_string()), value.to_string());
        Ok(())
    }

    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        Ok(self.values.lock().unwrap().get(&(service.to_string(), account.to_string())).cloned())
    }

    fn delete(&self, service: &str, account: &str) -> Result<(), String> {
        self.values.lock().unwrap().remove(&(service.to_string(), account.to_string()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_override_applies_to_the_inference_key_only() {
        let value = || Some("abcd".to_string());
        assert_eq!(override_for(SECRET_SERVICE, SECRET_ACCOUNT, value()), value());
        assert_eq!(override_for(SECRET_SERVICE, SECRET_ACCOUNT, Some(String::new())), None);
        assert_eq!(override_for(SECRET_SERVICE, SECRET_ACCOUNT, None), None);
        assert_eq!(override_for(crate::anchor::ANCHOR_SERVICE, crate::anchor::ANCHOR_ACCOUNT, value()), None);
        assert_eq!(override_for("com.poieweave.replay-node", "ed25519-key", value()), None);
        assert_eq!(override_for(SECRET_SERVICE, "other", value()), None);
    }

    #[test]
    fn failed_secret_tool_lookup_is_not_a_missing_secret() {
        assert_eq!(lookup_result(true, b"value\n", b""), Ok(Some("value".into())));
        assert_eq!(lookup_result(false, b"", b""), Ok(None));
        assert!(lookup_result(false, b"", b"secret-tool: Cannot autolaunch D-Bus").is_err());
        assert!(lookup_result(true, b"", b"").is_err());
    }

    /// Uses a keychain file of its own. Ignored by default because creating a
    /// keychain can change the user's keychain search list; CI runs it on macOS.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "creates a temporary keychain"]
    fn macos_keychain_distinguishes_missing_from_unreadable() {
        use security_framework::os::macos::keychain::{CreateOptions, SecKeychain};

        let _no_dialogs = SecKeychain::disable_user_interaction().unwrap();
        let path = std::env::temp_dir().join(format!("poieweave-test-{}.keychain", std::process::id()));
        let keychain = CreateOptions::new().password("test").create(&path).unwrap();
        let outcome = std::panic::catch_unwind(|| {
            assert_eq!(macos_store::get(&keychain, "service", "account"), Ok(None));
            macos_store::set(&keychain, "service", "account", "first \"quoted\" 值").unwrap();
            macos_store::set(&keychain, "service", "account", "second").unwrap();
            assert_eq!(macos_store::get(&keychain, "service", "account"), Ok(Some("second".into())));

            let lock = std::process::Command::new("security").arg("lock-keychain").arg(&path).status().unwrap();
            assert!(lock.success());
            assert!(macos_store::get(&keychain, "service", "account").is_err(), "locked is not missing");
            assert!(macos_store::set(&keychain, "service", "account", "replacement").is_err());

            keychain.clone().unlock(Some("test")).unwrap();
            assert_eq!(macos_store::get(&keychain, "service", "account"), Ok(Some("second".into())));
            macos_store::delete(&keychain, "service", "account").unwrap();
            macos_store::delete(&keychain, "service", "account").unwrap();
            assert_eq!(macos_store::get(&keychain, "service", "account"), Ok(None));
        });
        let _ = std::process::Command::new("security").arg("delete-keychain").arg(&path).status();
        outcome.unwrap();
    }
}
