// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 1 / Gate 6 slice: scrap-to-material recycling accounting. A failed or
//! retired asset of a given kind has a material composition; a recovery yield
//! splits it into recovered materials and loss while conserving mass, and the
//! recovered materials can be checked against a replacement build recipe.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssetMaterial {
    pub kind: String,
    pub materials: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScrapRecovery {
    pub kind: String,
    pub recovered: BTreeMap<String, f64>,
    pub lost: BTreeMap<String, f64>,
    pub recovery_efficiency: f64,
}

impl AssetMaterial {
    pub fn total_mass(&self) -> f64 {
        self.materials.values().sum()
    }

    /// Split the asset composition into recovered and lost materials.
    pub fn recycle(&self, recovery_efficiency: f64) -> Result<ScrapRecovery, String> {
        if !recovery_efficiency.is_finite() || !(0.0..=1.0).contains(&recovery_efficiency) {
            return Err("recovery_efficiency outside [0,1]".into());
        }
        let mut recovered = BTreeMap::new();
        let mut lost = BTreeMap::new();
        for (material, amount) in &self.materials {
            if !amount.is_finite() || *amount < 0.0 {
                return Err(format!("invalid material amount for {material}"));
            }
            recovered.insert(material.clone(), amount * recovery_efficiency);
            lost.insert(material.clone(), amount * (1.0 - recovery_efficiency));
        }
        Ok(ScrapRecovery { kind: self.kind.clone(), recovered, lost, recovery_efficiency })
    }
}

impl ScrapRecovery {
    pub fn recovered_mass(&self) -> f64 {
        self.recovered.values().sum()
    }

    pub fn lost_mass(&self) -> f64 {
        self.lost.values().sum()
    }

    /// Checks whether the recovered materials cover a replacement build.
    pub fn can_rebuild(&self, requirements: &BTreeMap<String, f64>) -> bool {
        requirements.iter().all(|(material, need)| self.recovered.get(material).copied().unwrap_or(0.0) + 1e-9 >= *need)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press_material() -> AssetMaterial {
        AssetMaterial {
            kind: "press".into(),
            materials: BTreeMap::from([("steel".to_string(), 8.0), ("copper".to_string(), 2.0)]),
        }
    }

    #[test]
    fn recycling_conserves_mass() {
        let material = press_material();
        let recovery = material.recycle(0.5).expect("recycle");
        assert_eq!(recovery.recovered.get("steel"), Some(&4.0));
        assert_eq!(recovery.recovered.get("copper"), Some(&1.0));
        assert_eq!(recovery.recovered_mass(), 5.0);
        assert_eq!(recovery.lost_mass(), 5.0);
        assert!((recovery.recovered_mass() + recovery.lost_mass() - material.total_mass()).abs() < 1e-9);
    }

    #[test]
    fn recovered_materials_cover_or_fail_replacement_build() {
        let recovery = press_material().recycle(0.5).expect("recycle");
        let manual = BTreeMap::from([("steel".to_string(), 2.0)]);
        assert!(recovery.can_rebuild(&manual));
        let heavy = BTreeMap::from([("steel".to_string(), 5.0)]);
        assert!(!recovery.can_rebuild(&heavy));
        let wrong_material = BTreeMap::from([("titanium".to_string(), 1.0)]);
        assert!(!recovery.can_rebuild(&wrong_material));
    }

    #[test]
    fn invalid_efficiency_is_rejected() {
        let material = press_material();
        assert!(material.recycle(-0.1).is_err());
        assert!(material.recycle(1.1).is_err());
        assert!(material.recycle(f64::NAN).is_err());
    }
}
