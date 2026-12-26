// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_ontology::identity::IdentityToken;
use poie_ontology::model::{
    AssetDoc, AssetStatus, FlowDoc, LotDoc, LotQuality, Model, ModelDoc, ProcessDoc, ResourceDoc, Verification,
    MODEL_SCHEMA,
};
use poie_viability::engine::{
    clear_identity_registry_for_research, register_identity_issuer, register_identity_token, revoke_identity_nonce,
    run_engine_with_repair_group_native, EngineOptions, EngineTermination, ExplicitRepairGroup, ExplicitRepairTask,
    RepairLifecycleMode,
};
use poie_viability::mac::install_identity_mac;
use std::collections::BTreeMap;

fn model() -> Model {
    let resources = vec![
        ResourceDoc {
            id: "ore".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        },
        ResourceDoc {
            id: "marker".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        },
    ];
    let assets = vec![AssetDoc {
        id: "machine-1".into(),
        kind: "machine".into(),
        status: AssetStatus::Available,
        status_evidence: None,
        requires: vec![],
        requires_any: vec![],
        provides: vec!["make".into()],
        capability_verification: BTreeMap::from([("make".to_string(), Verification::Verified)]),
        degraded: None,
        description: String::new(),
        capacity: 1,
    }];
    let processes = vec![ProcessDoc {
        id: "make-marker".into(),
        description: String::new(),
        inputs: vec![FlowDoc { resource: "ore".into(), quantity: "1 item".into() }],
        outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
        occupies: vec!["machine-1".into()],
        capacity_required: 1,
        accepted_qualities: vec![],
        requires_capabilities: vec!["make".into()],
        restores: vec![],
        creates_assets: vec![],
        commissions: vec![],
        duration: Some("10 s".into()),
        verification: Verification::Demonstrated,
        asset_mass_change: None,
        mass_tolerance: None,
        process_yield: None,
    }];
    Model::from_doc(ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "identity-enforcement".into(),
        description: String::new(),
        resources,
        assets,
        lots: vec![LotDoc {
            id: "lot0".into(),
            resource: "ore".into(),
            quantity: "10 item".into(),
            quality: LotQuality::Accepted,
            location: None,
            evidence: None,
        }],
        processes,
        services: vec![],
        asset_health: vec![],
        process_wear: vec![],
        process_repairs: vec![],
        process_scraps: vec![],
        native_semantics: true,
        capability_authorizations: vec![],
    })
    .expect("model")
}

fn run(model: &Model) -> (EngineTermination, f64) {
    let tasks = (0..2)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: "make-marker".into(),
            duration_s: 10.0,
            robot_alternatives: vec!["machine-1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    let group = ExplicitRepairGroup {
        group_id: "identity".into(),
        restoration_target: "machine-1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["machine-1".into()],
        alternative_pool: vec!["machine-1".into()],
        battery: None,
        load_kw: 0.0,
    };
    let native = run_engine_with_repair_group_native(model, &options, &group).expect("run");
    (native.outcome.termination, native.outcome.final_inventory.get("marker").copied().unwrap_or(0.0))
}

#[test]
fn identity_tokens_gate_canonical_capability_enforcement() {
    let model = model();
    let secret = b"issuer-secret";
    install_identity_mac().expect("install");
    clear_identity_registry_for_research();

    // Valid token: both steps execute.
    register_identity_issuer("issuer-a", secret);
    register_identity_token(
        IdentityToken::sign("issuer-a", secret, "machine-1", "make", 0.0, 100.0, "nonce-valid").expect("sign"),
    );
    let (termination, produced) = run(&model);
    assert!(matches!(termination, EngineTermination::CompletedHorizon), "{termination:?}");
    assert!((produced - 2.0).abs() < 1e-9, "{produced}");

    // Expired token: blocked before any step.
    clear_identity_registry_for_research();
    register_identity_issuer("issuer-a", secret);
    register_identity_token(
        IdentityToken::sign("issuer-a", secret, "machine-1", "make", 0.0, 5.0, "nonce-expired").expect("sign"),
    );
    let (termination, produced) = run(&model);
    assert!(matches!(termination, EngineTermination::Blocked(_)), "{termination:?}");
    assert_eq!(produced, 0.0);

    // Tampered token (capability changed after signature) is rejected.
    clear_identity_registry_for_research();
    register_identity_issuer("issuer-a", secret);
    let mut tampered =
        IdentityToken::sign("issuer-a", secret, "machine-1", "make", 0.0, 100.0, "nonce-tampered").expect("sign");
    tampered.capability = "stamp".into();
    register_identity_token(tampered);
    let (termination, produced) = run(&model);
    assert!(matches!(termination, EngineTermination::Blocked(_)), "{termination:?}");
    assert_eq!(produced, 0.0);

    // Revoked nonce blocks execution.
    clear_identity_registry_for_research();
    register_identity_issuer("issuer-a", secret);
    register_identity_token(
        IdentityToken::sign("issuer-a", secret, "machine-1", "make", 0.0, 100.0, "nonce-revoked").expect("sign"),
    );
    revoke_identity_nonce("nonce-revoked");
    let (termination, produced) = run(&model);
    assert!(matches!(termination, EngineTermination::Blocked(_)), "{termination:?}");
    assert_eq!(produced, 0.0);

    // Token without a registered issuer cannot authorize.
    clear_identity_registry_for_research();
    register_identity_token(
        IdentityToken::sign("issuer-a", secret, "machine-1", "make", 0.0, 100.0, "nonce-unknown").expect("sign"),
    );
    let (termination, _) = run(&model);
    assert!(matches!(termination, EngineTermination::Blocked(_)), "{termination:?}");

    clear_identity_registry_for_research();
}
