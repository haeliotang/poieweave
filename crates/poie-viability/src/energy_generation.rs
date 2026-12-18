// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Opt-in generalized electric-energy generator discovery.
//!
//! Historical `survival.rs` semantics are frozen with hardcoded `pv-1` /
//! `recharge-energy` identifiers (v57 certificates bind that file). This new
//! module provides the generalized path without changing legacy baselines.

use crate::survival::{BatteryLimits, EnergyFlow};
use poie_ontology::model::{AssetStatus, Model};
use std::collections::BTreeMap;

fn recharge_generation(model: &Model) -> Option<(Vec<String>, f64)> {
    let process = model.processes.iter().find(|process| {
        !process.occupies.is_empty()
            && process.duration_s.is_some_and(|duration| duration > 0.0)
            && process.outputs.iter().any(|output| output.resource == "electric-energy")
    })?;
    let duration = process.duration_s?;
    let output = process.outputs.iter().find(|output| output.resource == "electric-energy")?;
    Some((process.occupies.clone(), output.si / duration))
}

fn generation_j_per_s(model: &Model) -> Option<f64> {
    let (occupied, raw_j_per_s) = recharge_generation(model)?;
    let usable = occupied.iter().all(|id| {
        model.assets.get(id).is_some_and(|asset| {
            if asset.status != AssetStatus::Available {
                return false;
            }
            let health = model.asset_health.get(id).map(|entry| (entry.health, entry.min_health)).unwrap_or((1.0, 0.0));
            health.0 + 1e-9 >= health.1
        })
    });
    usable.then_some(raw_j_per_s)
}

/// Energy interval with declared-generator discovery. Does not assume any
/// fixture-specific process or asset id.
#[allow(dead_code)]
pub(crate) fn apply_energy_interval_general(
    model: &Model,
    inventory: &mut BTreeMap<String, f64>,
    elapsed_s: f64,
    battery: Option<BatteryLimits>,
    load_kw: f64,
) -> Result<EnergyFlow, f64> {
    if elapsed_s <= 0.0 {
        return Ok(EnergyFlow::default());
    }
    let energy = inventory.entry("electric-energy".into()).or_insert(0.0);
    let mut generated_j_per_s = 0.0;
    if let Some(raw_j_per_s) = generation_j_per_s(model) {
        generated_j_per_s = match battery {
            Some(battery) => raw_j_per_s.min(battery.charge_kw * 1000.0),
            None => raw_j_per_s,
        };
    }
    let generated_j = generated_j_per_s * elapsed_s;
    let requested_load_j = load_kw.max(0.0) * 1000.0 * elapsed_s;
    let available_j = *energy + generated_j - requested_load_j;
    if available_j < 0.0 {
        let load_rate = load_kw.max(0.0) * 1000.0;
        let net_rate = load_rate - generated_j_per_s;
        let time_to_empty = if net_rate > 0.0 { *energy / net_rate } else { 0.0 };
        *energy = 0.0;
        return Err(time_to_empty);
    }
    let mut curtailed_j = 0.0;
    *energy = available_j;
    if let Some(battery) = battery {
        let capacity_j = battery.capacity_kwh * 3_600_000.0;
        if *energy > capacity_j {
            curtailed_j = *energy - capacity_j;
            *energy = capacity_j;
        }
    }
    Ok(EnergyFlow { generated_j, load_j: requested_load_j, curtailed_j })
}

#[cfg(test)]
mod tests {
    use super::*;
    use poie_ontology::model::LotQuality;
    use std::path::PathBuf;

    fn base08_no_energy() -> Model {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml");
        let mut model = Model::load(&path).expect("base08");
        for lot in &mut model.lots {
            if lot.resource == "electric-energy" {
                lot.si = 0.0;
            }
        }
        model
    }

    #[test]
    fn opt_in_generator_uses_declared_process_and_occupied_asset() {
        let mut model = base08_no_energy();
        let pv = model.assets.get("pv-1").unwrap().clone();
        model.assets.remove("pv-1");
        let mut solar = pv;
        solar.id = "solar-array-9".into();
        solar.kind = "solar-array".into();
        solar.status = AssetStatus::Available;
        model.assets.insert("solar-array-9".into(), solar);
        let process = model.processes.iter_mut().find(|process| process.id == "recharge-energy").unwrap();
        process.id = "solar-charge".into();
        process.occupies = vec!["solar-array-9".into()];
        let mut inventory = BTreeMap::from([("electric-energy".to_string(), 0.0)]);
        let flow = apply_energy_interval_general(&model, &mut inventory, 3600.0, None, 0.0).expect("energy");
        assert!(flow.generated_j > 0.0, "declared generator should generate: {flow:?}");
        model.assets.get_mut("solar-array-9").unwrap().status = AssetStatus::Failed;
        let mut inventory = BTreeMap::from([("electric-energy".to_string(), 0.0)]);
        let flow = apply_energy_interval_general(&model, &mut inventory, 3600.0, None, 0.0).expect("energy");
        assert_eq!(flow.generated_j, 0.0);
        let _ = LotQuality::Accepted;
    }
}
