// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 4 slice: ICCR graphs evaluated through `poie-expansion` semantics.
//!
//! ICCR equipment/process data is converted into the shared `poie-ontology`
//! `Model`; expansion proposals then use the same structural-gain evaluator as
//! the rest of the industrial kernel.

use crate::model::Hypergraph;
use poie_expansion::proposal::{Commissioning, Construction, ExpansionProposal, ProposalAdds, Stage};
use poie_expansion::structural::{structural_gain, StructuralGain};
use poie_expansion::ExpansionError;
use poie_ontology::graph::Goal;
use poie_ontology::model::{
    AssetDoc, AssetStatus, FlowDoc, LotDoc, LotQuality, Model, ModelDoc, ModelError, ProcessDoc, ResourceDoc,
    Verification, MODEL_SCHEMA,
};
use std::collections::{BTreeMap, BTreeSet};

fn flow_unit(resource: &str) -> &'static str {
    if resource == "electric-energy" {
        "J"
    } else {
        "item"
    }
}

pub fn model_from_graph(graph: &Hypergraph) -> Result<Model, ModelError> {
    let resources: Vec<ResourceDoc> = graph
        .resources
        .iter()
        .map(|id| ResourceDoc {
            id: id.clone(),
            unit: if id == "electric-energy" { "J".into() } else { "item".into() },
            mass_per_unit: if id == "electric-energy" { None } else { Some("1 kg".into()) },
            description: String::new(),
            quality: LotQuality::Accepted,
        })
        .collect();
    let lots: Vec<LotDoc> = graph
        .initial_inventory
        .iter()
        .enumerate()
        .map(|(index, (resource, amount))| LotDoc {
            id: format!("lot{index}"),
            resource: resource.clone(),
            quantity: format!("{amount} {}", if resource == "electric-energy" { "J" } else { "item" }),
            quality: LotQuality::Accepted,
            location: None,
            evidence: None,
        })
        .collect();
    let mut assets: Vec<AssetDoc> = graph
        .equipment
        .iter()
        .map(|instance| {
            let kind = &graph.equipment_types[&instance.kind];
            AssetDoc {
                id: instance.id.clone(),
                kind: instance.kind.clone(),
                status: if instance.verified { AssetStatus::Available } else { AssetStatus::Unknown },
                status_evidence: None,
                requires: vec![],
                requires_any: vec![],
                provides: if instance.verified { kind.capabilities.iter().cloned().collect() } else { vec![] },
                capability_verification: if instance.verified {
                    kind.capabilities.iter().map(|capability| (capability.clone(), Verification::Verified)).collect()
                } else {
                    BTreeMap::new()
                },
                degraded: None,
                description: String::new(),
                capacity: 1,
            }
        })
        .collect();
    assets.push(AssetDoc {
        id: "robot-m1".into(),
        kind: "robot".into(),
        status: AssetStatus::Available,
        status_evidence: None,
        requires: vec![],
        requires_any: vec![],
        provides: vec![],
        capability_verification: BTreeMap::new(),
        degraded: None,
        description: String::new(),
        capacity: 1,
    });
    let processes: Vec<ProcessDoc> = graph
        .recipes
        .iter()
        .map(|recipe| {
            let mut outputs: Vec<FlowDoc> = recipe
                .outputs
                .iter()
                .map(|quantity| FlowDoc {
                    resource: quantity.resource.clone(),
                    quantity: format!("{} {}", quantity.amount, flow_unit(&quantity.resource)),
                })
                .collect();
            for output in &recipe.outputs_equipment {
                outputs.push(FlowDoc {
                    resource: format!(
                        "equipment-{}-{}",
                        if output.verified_on_completion { "verified" } else { "unverified" },
                        output.kind
                    ),
                    quantity: format!("{} item", output.count),
                });
            }
            ProcessDoc {
                id: recipe.id.clone(),
                description: String::new(),
                inputs: recipe
                    .inputs
                    .iter()
                    .map(|quantity| FlowDoc {
                        resource: quantity.resource.clone(),
                        quantity: format!("{} {}", quantity.amount, flow_unit(&quantity.resource)),
                    })
                    .collect(),
                outputs,
                occupies: vec!["robot-m1".into()],
                capacity_required: 1,
                accepted_qualities: vec![],
                requires_capabilities: recipe.requires_capabilities.iter().cloned().collect(),
                restores: vec![],
                creates_assets: vec![],
                commissions: vec![],
                duration: Some(format!("{} s", recipe.duration_s)),
                verification: Verification::Demonstrated,
                asset_mass_change: None,
                mass_tolerance: None,
                process_yield: None,
            }
        })
        .collect();
    Model::from_doc(ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "iccr-expansion-integration".into(),
        description: String::new(),
        resources,
        assets,
        lots,
        processes,
        services: vec![],
        asset_health: vec![],
        process_wear: vec![],
        process_repairs: vec![],
        process_scraps: vec![],
        native_semantics: true,
        capability_authorizations: vec![],
    })
}

fn empty_adds() -> ProposalAdds {
    ProposalAdds { resources: vec![], assets: vec![], processes: vec![], lots: vec![] }
}

/// Build a proposal that adds a stamping capability asset/process to an ICCR
/// base model. The additions enter at `Modeled`, as required before building.
pub fn stamping_expansion_proposal(id: &str) -> ExpansionProposal {
    let asset = AssetDoc {
        id: "press-expansion-1".into(),
        kind: "press".into(),
        status: AssetStatus::Available,
        status_evidence: None,
        requires: vec![],
        requires_any: vec![],
        provides: vec!["stamp".into()],
        capability_verification: BTreeMap::from([("stamp".to_string(), Verification::Modeled)]),
        degraded: None,
        description: "expansion press".into(),
        capacity: 1,
    };
    let process = ProcessDoc {
        id: "stamp-expansion".into(),
        description: String::new(),
        inputs: vec![FlowDoc { resource: "steel".into(), quantity: "1 item".into() }],
        outputs: vec![FlowDoc { resource: "part".into(), quantity: "1 item".into() }],
        occupies: vec!["robot-m1".into()],
        capacity_required: 1,
        accepted_qualities: vec![],
        requires_capabilities: vec!["stamp".into()],
        restores: vec![],
        creates_assets: vec![],
        commissions: vec![],
        duration: Some("10 s".into()),
        verification: Verification::Modeled,
        asset_mass_change: None,
        mass_tolerance: None,
        process_yield: None,
    };
    let mut adds = empty_adds();
    adds.assets.push(asset);
    adds.processes.push(process);
    ExpansionProposal {
        id: id.into(),
        title: "ICCR stamping expansion".into(),
        description: String::new(),
        adds,
        construction: Construction {
            duration_s: 3600.0,
            resources: vec![FlowDoc { resource: "steel".into(), quantity: "1 item".into() }],
            energy: None,
            assets: vec![],
            goals: vec![],
        },
        commissioning: Commissioning {
            required_verification: Verification::Demonstrated,
            inspection_method: "iccr-native-inspection".into(),
        },
        upkeep_resources: vec![],
        upkeep_processes: vec![],
        external_inputs: vec![],
        bootstrap_assets: vec![],
        bootstrap_resources: vec![],
        failure_modes: vec![],
    }
}

pub fn evaluate_stamping_expansion(
    base: &Model,
    proposal: &ExpansionProposal,
) -> Result<StructuralGain, ExpansionError> {
    let goals = vec![Goal::Obtain { resource: "part".into(), quantity: "1 item".parse().unwrap() }];
    structural_gain(base, proposal, &goals, Verification::Modeled)
}

pub fn stage_labels(gain: &StructuralGain) -> BTreeSet<&'static str> {
    gain.stages.iter().map(|stage| stage.stage.as_str()).collect()
}

pub fn all_stages() -> [Stage; 3] {
    Stage::ALL
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AssetOutput, EquipmentInstance, EquipmentType, Quantity, Recipe};
    use std::collections::{BTreeMap, BTreeSet};

    fn graph() -> Hypergraph {
        let smelt = Recipe {
            id: "smelt".into(),
            inputs: vec![Quantity { resource: "ore".into(), amount: 1.0 }],
            outputs: vec![Quantity { resource: "steel".into(), amount: 1.0 }],
            outputs_equipment: Vec::<AssetOutput>::new(),
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 10.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        };
        Hypergraph {
            resources: BTreeSet::from(["ore".into(), "steel".into(), "part".into()]),
            equipment_types: BTreeMap::from([(
                "press".to_string(),
                EquipmentType {
                    id: "press".into(),
                    capabilities: BTreeSet::from(["stamp".into()]),
                    initial_health: 1.0,
                    min_health: 0.2,
                    wear_per_use: 0.0,
                },
            )]),
            equipment: vec![EquipmentInstance {
                id: "bootstrap".into(),
                kind: "press".into(),
                health: 1.0,
                verified: true,
            }],
            recipes: vec![smelt],
            initial_inventory: BTreeMap::from([("ore".into(), 1.0), ("steel".into(), 2.0)]),
        }
    }

    fn graph_with_classic() -> Hypergraph {
        let mut graph = graph();
        graph.recipes.push(Recipe {
            id: "stamp-classic".into(),
            inputs: vec![Quantity { resource: "steel".into(), amount: 1.0 }],
            outputs: vec![Quantity { resource: "part".into(), amount: 1.0 }],
            outputs_equipment: Vec::new(),
            requires_capabilities: BTreeSet::from(["stamp".into()]),
            requires_equipment: vec![],
            duration_s: 10.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        });
        graph
    }

    #[test]
    fn construction_phase_service_loss_is_reported() {
        let base = model_from_graph(&graph_with_classic()).expect("model");
        let mut proposal = stamping_expansion_proposal("p-construction");
        proposal.construction.assets = vec!["bootstrap".into()];
        let gain = evaluate_stamping_expansion(&base, &proposal).expect("structural gain");
        assert!(
            gain.lost.iter().any(|outcome| outcome.label == "obtain:part"
                && outcome.stage == poie_expansion::proposal::Stage::DuringConstruction),
            "lost={:?}",
            gain.lost
        );
    }

    #[test]
    fn iccr_graph_evaluates_through_expansion_structural_gain() {
        let base = model_from_graph(&graph()).expect("model");
        let proposal = stamping_expansion_proposal("p1");
        let gain = evaluate_stamping_expansion(&base, &proposal).expect("structural gain");
        assert!(gain.gained.iter().any(|outcome| outcome.label == "obtain:part"), "gain={gain:?}");
        assert!(gain.lost.is_empty(), "loss={:?}", gain.lost);
        assert!(stage_labels(&gain).contains("commissioned"));
    }
    #[test]
    fn electric_energy_flows_round_trip_in_joules_not_items() {
        let mut graph = graph();
        graph.resources.insert("electric-energy".into());
        graph.recipes.push(Recipe {
            id: "energy-consumer".into(),
            inputs: vec![
                Quantity { resource: "ore".into(), amount: 1.0 },
                Quantity { resource: "electric-energy".into(), amount: 5.0 },
            ],
            outputs: vec![Quantity { resource: "steel".into(), amount: 1.0 }],
            outputs_equipment: Vec::new(),
            requires_capabilities: BTreeSet::new(),
            requires_equipment: vec![],
            duration_s: 10.0,
            energy_j: 0.0,
            waste: vec![],
            verified: true,
        });
        let model = model_from_graph(&graph).expect("model");
        let process = model.processes.iter().find(|process| process.id == "energy-consumer").unwrap();
        assert_eq!(model.resources["electric-energy"].unit.symbol, "J");
        assert_eq!(process.inputs.len(), 2);
        let energy = process.inputs.iter().find(|input| input.resource == "electric-energy").unwrap();
        assert!((energy.si - 5.0).abs() < 1e-9, "{energy:?}");
    }
}
