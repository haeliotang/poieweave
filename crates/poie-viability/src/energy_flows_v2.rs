// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Correct per-process electric-energy flow semantics for ICCR-III.
//!
//! Legacy engine step-material code subtracts `electric-energy` outputs from
//! inventory and counts them as consumption (E3). This new module implements
//! the physically correct convention: energy inputs consume inventory, energy
//! outputs add inventory. It is additive and not wired to the v57-frozen engine;
//! future engine versions should call it.

use poie_ontology::model::{Model, Process};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProcessFlowDelta {
    pub inventory_delta_j: BTreeMap<String, f64>,
    pub energy_in_j: f64,
    pub energy_out_j: f64,
    pub material_in_si: BTreeMap<String, f64>,
    pub material_out_si: BTreeMap<String, f64>,
}

/// Compute one process firing's resource/energy delta. Electric-energy inputs
/// are consumption; electric-energy outputs are generation/credit (never
/// subtracted). All other flows keep their sign.
pub fn process_flow_delta(process: &Process) -> Result<ProcessFlowDelta, String> {
    let mut delta = ProcessFlowDelta::default();
    for input in &process.inputs {
        if input.si < 0.0 || !input.si.is_finite() {
            return Err(format!("invalid input quantity for {} in {}", input.resource, process.id));
        }
        if input.resource == "electric-energy" {
            delta.energy_in_j += input.si;
        } else {
            *delta.material_in_si.entry(input.resource.clone()).or_insert(0.0) += input.si;
        }
        *delta.inventory_delta_j.entry(input.resource.clone()).or_insert(0.0) -= input.si;
    }
    for output in &process.outputs {
        if output.si < 0.0 || !output.si.is_finite() {
            return Err(format!("invalid output quantity for {} in {}", output.resource, process.id));
        }
        if output.resource == "electric-energy" {
            delta.energy_out_j += output.si;
        } else {
            *delta.material_out_si.entry(output.resource.clone()).or_insert(0.0) += output.si;
        }
        *delta.inventory_delta_j.entry(output.resource.clone()).or_insert(0.0) += output.si;
    }
    Ok(delta)
}

/// Apply one firing to inventory; fail closed on insufficient inputs.
pub fn apply_process_flow_delta(
    inventory: &mut BTreeMap<String, f64>,
    process: &Process,
) -> Result<ProcessFlowDelta, String> {
    let delta = process_flow_delta(process)?;
    for (resource, amount) in &delta.inventory_delta_j {
        if *amount < 0.0 {
            let available = inventory.get(resource).copied().unwrap_or(0.0);
            if available + 1e-9 < -*amount {
                return Err(format!(
                    "insufficient {resource} for process {}: need {} have {available}",
                    process.id, -*amount
                ));
            }
        }
    }
    for (resource, amount) in &delta.inventory_delta_j {
        *inventory.entry(resource.clone()).or_insert(0.0) += *amount;
    }
    Ok(delta)
}

/// Convenience: find the first process with a given id in a model.
pub fn process_by_id<'a>(model: &'a Model, id: &str) -> Option<&'a Process> {
    model.processes.iter().find(|process| process.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn base08() -> Model {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml");
        Model::load(&path).expect("base08")
    }

    #[test]
    fn electric_energy_outputs_add_inventory_and_inputs_consume_it() {
        let model = base08();
        let generator = process_by_id(&model, "recharge-energy").expect("recharge-energy");
        let mut inventory = BTreeMap::from([("electric-energy".to_string(), 0.0)]);
        let delta = apply_process_flow_delta(&mut inventory, generator).expect("apply generator");
        assert!(delta.energy_out_j > 0.0, "generator must produce energy: {delta:?}");
        assert_eq!(delta.energy_in_j, 0.0);
        assert_eq!(inventory["electric-energy"], delta.energy_out_j);
        // Find a process that consumes electric-energy and verify it decreases.
        let consumer = model
            .processes
            .iter()
            .find(|process| {
                process.id != "recharge-energy"
                    && process.inputs.iter().any(|input| input.resource == "electric-energy")
            })
            .expect("energy consumer");
        let mut inventory = BTreeMap::from([("electric-energy".to_string(), 1e12)]);
        for input in &consumer.inputs {
            if input.resource != "electric-energy" {
                inventory.insert(
                    input.resource.clone(),
                    inventory.get(&input.resource).copied().unwrap_or(0.0) + input.si + 1.0,
                );
            }
        }
        let before = inventory["electric-energy"];
        let delta = apply_process_flow_delta(&mut inventory, consumer).expect("apply consumer");
        assert!(delta.energy_in_j > 0.0);
        assert_eq!(inventory["electric-energy"], before - delta.energy_in_j);
    }
}
