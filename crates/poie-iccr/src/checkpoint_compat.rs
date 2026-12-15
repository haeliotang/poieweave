// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 7 slice: declared legacy checkpoint envelope migration.
//!
//! The canonical loader accepts only `poie.repair-checkpoint-file/v12`. This
//! module migrates a declared v11 envelope whose payload layout is identical to
//! v12, preserving the checkpoint commitment. Unknown schemas are rejected.

pub const LEGACY_CHECKPOINT_SCHEMA: &str = "poie.repair-checkpoint-file/v11";
pub const CURRENT_CHECKPOINT_SCHEMA: &str = "poie.repair-checkpoint-file/v12";

pub fn migrate_checkpoint_envelope(json: &str) -> Result<String, String> {
    let mut value: serde_json::Value =
        serde_json::from_str(json).map_err(|error| format!("invalid checkpoint json: {error}"))?;
    let schema = value.get("schema").and_then(|schema| schema.as_str()).unwrap_or_default().to_string();
    if schema == CURRENT_CHECKPOINT_SCHEMA {
        return Ok(json.to_string());
    }
    if schema != LEGACY_CHECKPOINT_SCHEMA {
        return Err(format!("unsupported checkpoint schema {schema:?}"));
    }
    let state_hash = value
        .pointer("/checkpoint/state_hash")
        .and_then(|hash| hash.as_str())
        .ok_or_else(|| "legacy checkpoint missing state_hash".to_string())?;
    if !state_hash.starts_with("sha256:") && state_hash.len() < 16 {
        return Err("legacy checkpoint state_hash looks invalid".into());
    }
    value["schema"] = serde_json::Value::String(CURRENT_CHECKPOINT_SCHEMA.to_string());
    serde_json::to_string(&value).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v11_envelope_is_migrated_and_unknown_schema_rejected() {
        let legacy = r#"{"schema":"poie.repair-checkpoint-file/v11","checkpoint":{"state_hash":"deadbeefdeadbeef"}}"#;
        let migrated = migrate_checkpoint_envelope(legacy).expect("migrate");
        let value: serde_json::Value = serde_json::from_str(&migrated).expect("json");
        assert_eq!(value["schema"], CURRENT_CHECKPOINT_SCHEMA);
        assert_eq!(value["checkpoint"]["state_hash"], "deadbeefdeadbeef");
        assert!(migrate_checkpoint_envelope(r#"{"schema":"poie.repair-checkpoint-file/v9","checkpoint":{}}"#).is_err());
        assert!(migrate_checkpoint_envelope(r#"{"schema":"poie.repair-checkpoint-file/v11","checkpoint":{}}"#).is_err());
    }
}
