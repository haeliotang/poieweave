// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::model_graph::{available_equipment_kinds, graph_from_model};
use poie_ontology::model::{
    AssetDoc, AssetHealthDoc, AssetStatus, CapabilityAuthorizationDoc, CreatesAssetDoc, FlowDoc, LotDoc, LotQuality,
    Model, ModelDoc, ProcessDoc, ResourceDoc, Verification, MODEL_SCHEMA,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn graph_from_model_preserves_creation_occupancy_and_health_constraints() {
    let resource = |id: &str| ResourceDoc {
        id: id.into(),
        unit: "item".into(),
        mass_per_unit: None,
        description: String::new(),
        quality: LotQuality::Accepted,
    };
    let asset = |id: &str, kind: &str| AssetDoc {
        id: id.into(),
        kind: kind.into(),
        status: AssetStatus::Available,
        status_evidence: Some("fixture".into()),
        requires: vec![],
        requires_any: vec![],
        provides: vec!["make".into()],
        capability_verification: BTreeMap::new(),
        degraded: None,
        description: String::new(),
        capacity: 1,
    };
    let mut doc = ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "graph-from-model-alignment".into(),
        description: String::new(),
        resources: vec![resource("ore"), resource("marker")],
        assets: vec![asset("lathe-1", "lathe"), asset("mill-1", "mill")],
        lots: vec![LotDoc {
            id: "lot0".into(),
            resource: "ore".into(),
            quantity: "2 item".into(),
            quality: LotQuality::Accepted,
            location: None,
            evidence: None,
        }],
        processes: vec![ProcessDoc {
            id: "make-press".into(),
            description: String::new(),
            inputs: vec![FlowDoc { resource: "ore".into(), quantity: "1 item".into() }],
            outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
            occupies: vec!["lathe-1".into()],
            capacity_required: 1,
            accepted_qualities: vec![],
            requires_capabilities: vec!["make".into()],
            restores: vec![],
            creates_assets: vec![CreatesAssetDoc {
                kind: "press".into(),
                count: 1,
                provides: vec!["stamp".into()],
                capability_verification: BTreeMap::new(),
                status_evidence: Some("created".into()),
                verified_on_completion: true,
            }],
            commissions: vec![],
            duration: Some("10 s".into()),
            verification: Verification::Demonstrated,
            asset_mass_change: None,
            mass_tolerance: None,
            process_yield: None,
        }],
        services: vec![],
        asset_health: vec![
            AssetHealthDoc { id: "lathe-1".into(), health: 0.6, min_health: 0.5 },
            AssetHealthDoc { id: "mill-1".into(), health: 1.0, min_health: 0.2 },
        ],
        process_wear: vec![],
        process_repairs: vec![],
        process_scraps: vec![],
        native_semantics: true,
        capability_authorizations: Vec::<CapabilityAuthorizationDoc>::new(),
    };
    // A degraded lathe is representable and must not be treated as an available provider.
    doc.assets[0].status = AssetStatus::Degraded;
    let model = Model::from_doc(doc).expect("model");
    let graph = graph_from_model(&model);
    let recipe = &graph.recipes[0];
    assert_eq!(recipe.outputs_equipment.len(), 1);
    assert_eq!(recipe.outputs_equipment[0].kind, "press");
    assert_eq!(recipe.outputs_equipment[0].count, 1);
    assert!(recipe.outputs_equipment[0].verified_on_completion);
    assert_eq!(recipe.requires_equipment, vec!["lathe".to_string()]);
    assert!(graph.equipment.iter().all(|item| item.id != "lathe-1"), "degraded lathe must not be usable");
    // Degraded lathe has no usable instance, so its kind never becomes available.
    assert!(graph.equipment.iter().all(|item| item.kind != "lathe"));
    assert_eq!(graph.equipment_types["press"].capabilities, BTreeSet::from(["stamp".to_string()]));
    // The unhealthy lathe is not advertised as available; the healthy mill is.
    assert_eq!(available_equipment_kinds(&model), BTreeSet::from(["mill".to_string()]));
}
