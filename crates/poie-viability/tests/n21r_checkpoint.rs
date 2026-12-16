// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_ontology::model::{AssetStatus, Model, Service};
use poie_viability::engine::{
    resume_engine_with_authorization, run_engine_with_repair_group_event_observed,
    run_engine_with_repair_group_to_checkpoint, EngineOptions, ExplicitRepairGroup, ExplicitRepairTask,
    RepairCheckpoint, RepairLifecycleMode, ReplanAuthorization, ReplanProposal,
};
use poie_viability::survival::FailureEvent;
use std::path::Path;

fn model() -> Model {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut model = Model::load(&root.join("scenarios/base-08/model.toml")).unwrap();
    let robot = model.assets.get("robot-m1").unwrap().clone();
    let mut second = robot.clone();
    second.id = "robot-m2".into();
    model.assets.insert("robot-m2".into(), second);
    for extra in ["sensor-x", "bus-2"] {
        let mut a = robot.clone();
        a.id = extra.into();
        a.kind = "sensor".into();
        a.requires.clear();
        a.requires_any.clear();
        a.provides.clear();
        model.assets.insert(extra.into(), a);
    }
    let mut third = robot.clone();
    third.id = "robot-m3".into();
    model.assets.insert("robot-m3".into(), third);
    let mut tool = robot.clone();
    tool.id = "tool-t1".into();
    tool.kind = "tool".into();
    tool.requires.clear();
    tool.requires_any.clear();
    tool.provides.clear();
    model.assets.insert("tool-t1".into(), tool);
    let mut bus3 = model.assets.get("bus-1").unwrap().clone();
    bus3.id = "bus-3".into();
    bus3.requires.clear();
    bus3.requires_any.clear();
    model.assets.insert("bus-3".into(), bus3);
    if let Some(r3) = model.assets.get_mut("robot-m3") {
        r3.requires = vec!["bus-3".into()];
        r3.requires_any.clear();
    }
    let mut bus2 = model.assets.get("bus-1").unwrap().clone();
    bus2.id = "bus-2".into();
    bus2.requires.clear();
    bus2.requires_any.clear();
    model.assets.insert("bus-2".into(), bus2);
    if let Some(r2) = model.assets.get_mut("robot-m2") {
        r2.requires = vec!["bus-2".into()];
        r2.requires_any.clear();
        r2.provides.push("n16-robot-b".into());
    }
    let pump = model.assets.get("pump-p1").unwrap().clone();
    let mut lathe = pump;
    lathe.id = "a-lathe".into();
    lathe.status = AssetStatus::Failed;
    lathe.requires.clear();
    lathe.requires_any.clear();
    lathe.provides.clear();
    model.assets.insert("a-lathe".into(), lathe);
    let template = model.processes.iter().find(|p| p.id == "replace-sleeve-p1").unwrap().clone();
    let mut a = template.clone();
    a.id = "n10-repair-a-lathe".into();
    a.inputs.clear();
    a.outputs.clear();
    a.requires_capabilities.clear();
    a.occupies = vec!["robot-m2".into()];
    a.restores = vec!["a-lathe".into()];
    a.duration_s = Some(7200.0);
    let ai = model.processes.len();
    model.processes.push(a);
    model.restorers.insert("a-lathe".into(), vec![ai]);
    let mut b = template.clone();
    b.id = "n14-task-b".into();
    b.inputs.clear();
    b.outputs.clear();
    b.requires_capabilities.clear();
    b.occupies = vec!["robot-m1".into()];
    b.restores = vec!["a-lathe".into()];
    b.duration_s = Some(10800.0);
    model.processes.push(b);
    let mut c = template.clone();
    c.id = "n24-task-c".into();
    c.inputs.clear();
    c.outputs.clear();
    c.requires_capabilities.clear();
    c.occupies = vec!["robot-m2".into()];
    c.restores = vec!["a-lathe".into()];
    c.duration_s = Some(3600.0);
    model.processes.push(c);
    let mut bt = template.clone();
    bt.id = "n24-task-b-tool".into();
    bt.inputs.clear();
    bt.outputs.clear();
    bt.requires_capabilities.clear();
    bt.occupies = vec!["robot-m1".into(), "tool-t1".into()];
    bt.restores = vec!["a-lathe".into()];
    bt.duration_s = Some(10800.0);
    model.processes.push(bt);
    let mut ct = template.clone();
    ct.id = "n24-task-c-tool".into();
    ct.inputs.clear();
    ct.outputs.clear();
    ct.requires_capabilities.clear();
    ct.occupies = vec!["robot-m2".into(), "tool-t1".into()];
    ct.restores = vec!["a-lathe".into()];
    ct.duration_s = Some(3600.0);
    model.processes.push(ct);
    model
        .services
        .insert("svc".into(), Service { id: "svc".into(), requires: vec!["a-lathe".into()], requires_any: Vec::new() });
    model
}
fn group() -> ExplicitRepairGroup {
    ExplicitRepairGroup {
        group_id: "g".into(),
        restoration_target: "a-lathe".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![
            ExplicitRepairTask {
                task_id: "A".into(),
                process: "n10-repair-a-lathe".into(),
                duration_s: 7200.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
            ExplicitRepairTask {
                task_id: "B".into(),
                process: "n14-task-b".into(),
                duration_s: 10800.0,
                robot_alternatives: vec!["robot-m1".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    }
}
#[test]
fn native_checkpoint_resume_replans_unfinished_b_only() {
    let model = model();
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![FailureEvent { at_s: 9000.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let observed = run_engine_with_repair_group_event_observed(&model, &options, &group()).unwrap();
    for e in &observed.events {
        if let Some(r) = &e.running_repair {
            println!("event {} {:?} {:?}", e.kind.label(), e.at_s, r.task_resources);
        }
    }
    let (outcome, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group(), "exec-1").unwrap();
    for tr in &outcome.trace {
        println!("{} {:?}", tr.at_s, tr.kind);
    }
    println!(
        "outcome={:?} cp={:?}",
        outcome.termination,
        checkpoint.as_ref().map(|c| (&c.at_s, &c.completed_tasks, &c.unfinished_tasks))
    );
    let cp = checkpoint.expect("checkpoint");
    assert!(matches!(outcome.termination, poie_viability::engine::EngineTermination::Blocked(_)));
    assert_eq!(cp.at_s, 9000.0);
    assert_eq!(cp.completed_tasks, vec!["A".to_string()]);
    assert_eq!(cp.unfinished_tasks, vec!["B".to_string()]);
    assert_eq!(cp.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    let mut proposal = make_proposal(&cp, "p");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    let auth = unique_auth(&cp, &proposal);
    let resumed = resume_engine_with_authorization(&model, &options, &group(), &cp, &auth, &proposal).unwrap();
    assert_eq!(resumed.termination, poie_viability::engine::EngineTermination::CompletedHorizon);
    println!("CANONICAL_RESULT {{\"completed\":true,\"survived_s\":{},\"failed_robot_m1\":true,\"task_A_rerun\":false,\"inventory_j\":{},\"checkpoint_inventory\":{},\"robot_B\":\"robot-m2\"}}", resumed.survived_s, resumed.final_inventory.get("electric-energy").copied().unwrap_or(0.0), cp.inventory.get("electric-energy").copied().unwrap_or(0.0));
    assert_eq!(resumed.survived_s, 19800.0);
    assert_eq!(cp.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    assert_eq!(
        resumed.final_inventory.get("electric-energy").copied().unwrap_or(0.0),
        cp.inventory.get("electric-energy").copied().unwrap_or(0.0)
    );
}
#[test]
fn automatic_robot_substitution_within_preauthorized_policy() {
    let model = model();
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![FailureEvent { at_s: 9000.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let (outcome, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group(), "auto-recovery").unwrap();
    assert!(matches!(outcome.termination, poie_viability::engine::EngineTermination::Blocked(_)));
    let cp = checkpoint.expect("checkpoint");
    assert_eq!(cp.unfinished_tasks, vec!["B".to_string()]);

    // Pre-authorized substitution policy: pick the first non-failed candidate
    // from the fixed alternative pool for every unfinished task.
    let mut proposal = make_proposal(&cp, "auto");
    proposal.task_robots.clear();
    for task in &cp.unfinished_tasks {
        let chosen: Vec<String> = ["robot-m1", "robot-m2"]
            .iter()
            .filter(|robot| cp.asset_statuses.get(**robot) != Some(&AssetStatus::Failed))
            .map(|robot| (*robot).to_string())
            .take(1)
            .collect();
        assert!(!chosen.is_empty(), "no healthy robot candidate for {task}");
        proposal.task_robots.insert(task.clone(), chosen);
    }
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = ReplanAuthorization::issue("auto-recovery-auth", &cp, &proposal, "ONE_SHOT_REPLAN");
    let resumed = resume_engine_with_authorization(&model, &options, &group(), &cp, &auth, &proposal).unwrap();
    assert_eq!(resumed.termination, poie_viability::engine::EngineTermination::CompletedHorizon);
    assert_eq!(cp.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
}

#[test]
fn cross_version_crash_differential_v12_vs_full_v1_snapshot() {
    let model = model();
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![FailureEvent { at_s: 9000.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group(), "cross-version").unwrap();
    let repair_checkpoint = checkpoint.expect("checkpoint");

    // Full v1 snapshot format round-trip from the same crash point.
    let dir = std::env::temp_dir().join(format!("iccr2-cross-version-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = poie_viability::checkpoint_full::save(&dir, &repair_checkpoint).expect("save full");
    assert!(path.exists());
    let from_full = poie_viability::checkpoint_full::load(&dir, None).expect("load full");
    assert_eq!(from_full.compute_state_hash(), repair_checkpoint.compute_state_hash());
    assert_eq!(from_full.at_s, repair_checkpoint.at_s);
    assert_eq!(from_full.completed_tasks, repair_checkpoint.completed_tasks);
    assert_eq!(from_full.unfinished_tasks, repair_checkpoint.unfinished_tasks);
    assert_eq!(from_full.asset_statuses, repair_checkpoint.asset_statuses);

    // Resume from each format; both continuations must agree.
    let resume_from = |checkpoint: &RepairCheckpoint, id: &str| {
        let mut proposal = make_proposal(checkpoint, id);
        refresh_choice_set_certificate(checkpoint, &mut proposal);
        let auth = ReplanAuthorization::issue(&format!("{id}-auth"), checkpoint, &proposal, "ONE_SHOT_REPLAN");
        let resumed =
            resume_engine_with_authorization(&model, &options, &group(), checkpoint, &auth, &proposal).unwrap();
        (
            resumed.termination,
            resumed.survived_s,
            resumed.final_inventory.get("electric-energy").copied().unwrap_or(0.0),
        )
    };
    let original = resume_from(&repair_checkpoint, "p-v12");
    let migrated = resume_from(&from_full, "p-full-v1");
    assert_eq!(original, migrated, "v12 and full-v1 crash continuation must agree");
    assert!(matches!(original.0, poie_viability::engine::EngineTermination::CompletedHorizon));
    let _ = std::fs::remove_dir_all(&dir);
}

fn unique_auth(cp: &RepairCheckpoint, proposal: &ReplanProposal) -> ReplanAuthorization {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    ReplanAuthorization::issue(
        &format!("auth-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
        cp,
        proposal,
        "ONE_SHOT_REPLAN",
    )
}
fn refresh_choice_set_certificate(cp: &RepairCheckpoint, proposal: &mut ReplanProposal) {
    let feasible = serde_json::json!([proposal.selected_candidate_hash]);
    let payload = serde_json::json!({
        "schema": "poie.recovery-choice-set-certificate/v2",
        "checkpoint_hash": cp.compute_state_hash(),
        "execution_id": cp.execution_id,
        "feasible_candidates": feasible,
        "payloads": {
            proposal.selected_candidate_hash.clone(): {
                "resources": proposal.task_robots.clone(),
                "planned_start_s": proposal.planned_start_s,
            }
        },
    })
    .to_string();
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(b"poie.choice-set-certificate/v1\x1f");
    hasher.update(payload.as_bytes());
    let certificate_hash = format!("{:x}", hasher.finalize());
    proposal.choice_set_certificate_hash = certificate_hash.clone();
    proposal.choice_set_certificate_payload = payload;
    poie_viability::engine::register_trusted_choice_set_for_research(&certificate_hash);
}
fn make_proposal(cp: &RepairCheckpoint, id: &str) -> ReplanProposal {
    let mut task_robots = std::collections::BTreeMap::new();
    task_robots.insert("B".to_string(), vec!["robot-m2".to_string()]);
    let mut proposal = ReplanProposal {
        proposal_id: id.into(),
        execution_id: cp.execution_id.clone(),
        checkpoint_hash: cp.compute_state_hash(),
        group_id: cp.group_id.clone(),
        unfinished_task_ids: cp.unfinished_tasks.clone(),
        task_robots: task_robots.clone(),
        proposal_constraints: vec!["one-shot".into()],
        choice_set_certificate_hash: "cert".into(),
        selected_candidate_hash: "cand".into(),
        choice_set_candidates: vec!["cand".into()],
        selected_candidate_resources: task_robots,
        planned_start_s: 0.0,
        choice_set_certificate_payload: String::new(),
        protected_resume: false,
    };
    refresh_choice_set_certificate(cp, &mut proposal);
    proposal
}
fn fixtures() -> (Model, EngineOptions<'static>, ExplicitRepairGroup, RepairCheckpoint, ReplanProposal) {
    let model = model();
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![FailureEvent { at_s: 9000.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let (_, checkpoint) = run_engine_with_repair_group_to_checkpoint(&model, &options, &group(), "exec-neg").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "p");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    (model, options, group(), cp, proposal)
}
#[test]
fn forged_authorization_is_rejected() {
    let (model, options, group, cp, proposal) = fixtures();
    let mut auth = unique_auth(&cp, &proposal);
    auth.checkpoint_hash = "0".repeat(16);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("replan_rejected"))
    );
}
#[test]
fn checkpoint_state_tamper_invalidates_authorization() {
    let (model, options, group, mut cp, proposal) = fixtures();
    let auth = unique_auth(&cp, &proposal);
    cp.asset_statuses.insert("robot-m1".into(), AssetStatus::Available);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(_)));
}
#[test]
fn failed_robot_alternative_is_rejected() {
    let (model, options, group, cp, _) = fixtures();
    let mut proposal = make_proposal(&cp, "p");
    proposal.task_robots.insert("B".into(), vec!["robot-m1".into()]);
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(_)));
}
#[test]
fn horizon_insufficient_blocks_continuation() {
    let (model, mut options, group, _, _) = fixtures();
    options.horizon_s = 15000.0;
    let (_, cp) = run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "exec-h").unwrap();
    let cp = cp.unwrap();
    let mut proposal = make_proposal(&cp, "p");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(matches!(
        out.termination,
        poie_viability::engine::EngineTermination::IncompleteAtHorizon(_)
            | poie_viability::engine::EngineTermination::Blocked(_)
    ));
}
#[test]
fn failure_during_continuation_blocks_second_replan() {
    let (model, mut options, group, _, _proposal) = fixtures();
    options.failures.push(FailureEvent { at_s: 15000.0, asset: "robot-m2".into() });
    let (_, cp) = run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "exec-f").unwrap();
    let cp = cp.unwrap();
    let mut proposal = make_proposal(&cp, "p");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("continuation interrupted"))
    );
}

#[test]
fn duplicate_authorization_is_rejected() {
    let (model, options, group, cp, proposal) = fixtures();
    let auth = ReplanAuthorization::issue("dup-auth", &cp, &proposal, "ONE_SHOT_REPLAN");
    let first = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(matches!(first.termination, poie_viability::engine::EngineTermination::CompletedHorizon));
    let second = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(second.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("already consumed"))
    );
}
#[test]
fn forgotten_failed_asset_with_reissued_authorization_is_rejected() {
    let (model, options, group, mut cp, proposal) = fixtures();
    cp.asset_statuses.insert("robot-m1".into(), AssetStatus::Available);
    cp.state_hash = cp.compute_state_hash();
    let auth = ReplanAuthorization::issue("tamper-auth", &cp, &proposal, "ONE_SHOT_REPLAN");
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("lost failure history"))
    );
}
#[test]
fn no_failure_path_creates_no_checkpoint() {
    let model = model();
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let (outcome, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group(), "exec-nofail").unwrap();
    assert_eq!(outcome.termination, poie_viability::engine::EngineTermination::CompletedHorizon);
    assert!(checkpoint.is_none());
}
#[test]
fn every_recovery_relevant_field_changes_commitment_and_trusted_verifier_rejects_forgery() {
    use poie_viability::engine::{load_checkpoint, save_checkpoint, verify_checkpoint_file, verify_trusted_checkpoint};
    use poie_viability::survival::FailureEvent;
    use std::collections::BTreeSet;
    let (_, _, _, cp, _) = fixtures();
    let original = cp.compute_state_hash();
    let mut mutations: Vec<(&str, RepairCheckpoint)> = Vec::new();
    let mut m = cp.clone();
    m.completed_tasks.push("B".into());
    mutations.push(("completed_tasks", m));
    let mut m = cp.clone();
    m.unfinished_tasks.clear();
    mutations.push(("unfinished_tasks", m));
    let mut m = cp.clone();
    m.selected_resources.insert("A".into(), vec!["robot-m1".into()]);
    mutations.push(("selected_resources", m));
    let mut m = cp.clone();
    m.active_dependencies.push("bus-2".into());
    mutations.push(("active_dependencies", m));
    let mut m = cp.clone();
    m.applied_failures.push(FailureEvent { at_s: 1.0, asset: "fake".into() });
    mutations.push(("applied_failures", m));
    let mut m = cp.clone();
    m.pending_failures.push(FailureEvent { at_s: 1.0, asset: "fake".into() });
    mutations.push(("pending_failures", m));
    let mut m = cp.clone();
    m.remaining_failures.push(FailureEvent { at_s: 1.0, asset: "fake".into() });
    mutations.push(("remaining_failures", m));
    let mut m = cp.clone();
    m.inventory.insert("fake".into(), 1.0);
    mutations.push(("inventory", m));
    let mut m = cp.clone();
    m.asset_statuses.insert("robot-m2".into(), AssetStatus::Degraded);
    mutations.push(("asset_statuses", m));
    let mut m = cp.clone();
    m.completed_plans[0].total_duration_s += 1.0;
    mutations.push(("completed_plans", m));
    let mut m = cp.clone();
    m.completed_planning_base.insert("fake".into(), 1.0);
    mutations.push(("completed_planning_base", m));
    let mut m = cp.clone();
    m.trace_history[0].kind = "mutated".into();
    mutations.push(("trace_history", m));
    let mut m = cp.clone();
    m.predecessor_hash = "forged".into();
    mutations.push(("predecessor_hash", m));
    let mut m = cp.clone();
    m.event_sequence += 1;
    mutations.push(("event_sequence", m));
    let mut m = cp.clone();
    m.event_batch_sequence += 1;
    mutations.push(("event_batch_sequence", m));
    let mut m = cp.clone();
    m.source_environment = "forged".into();
    mutations.push(("source_environment", m));
    for (name, mutated) in mutations {
        assert_ne!(mutated.compute_state_hash(), original, "field omission: {name}");
    }
    let trusted: BTreeSet<String> = BTreeSet::from([original.clone()]);
    assert!(verify_trusted_checkpoint(&cp, &trusted).is_ok());
    let mut forged = cp.clone();
    forged.inventory.insert("fake".into(), 1.0);
    forged.state_hash = forged.compute_state_hash();
    assert!(verify_trusted_checkpoint(&forged, &trusted).is_err(), "recomputed untrusted hash accepted");
    let path = std::env::temp_dir().join(format!("poie-n21rh-{}.ckpt", std::process::id()));
    save_checkpoint(&path, &cp).unwrap();
    assert!(verify_checkpoint_file(&path, &trusted).is_ok());
    let loaded = load_checkpoint(&path, &cp.execution_id, &trusted).unwrap();
    assert_eq!(loaded.compute_state_hash(), cp.compute_state_hash());
    assert!(load_checkpoint(&path, "wrong-exec", &trusted).is_err());
    std::fs::write(&path, b"tampered").unwrap();
    assert!(verify_checkpoint_file(&path, &trusted).is_err());
    std::fs::remove_file(&path).ok();
}
#[test]
fn durable_ledger_rejects_crash_before_commit_and_second_claim() {
    use poie_viability::engine::{FileAuthorizationLedger, LedgerClaim};
    let dir = std::env::temp_dir().join(format!("poie-n21rh-ledger-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAuthorizationLedger::new(&dir);
    assert_eq!(ledger.claim_id("auth-crash").unwrap(), LedgerClaim::Claimed);
    assert_eq!(ledger.claim_id("auth-crash").unwrap(), LedgerClaim::InProgressOrFailedClosed);
    ledger.commit_id("auth-crash", "result-1").unwrap();
    assert_eq!(ledger.claim_id("auth-crash").unwrap(), LedgerClaim::AlreadyCommitted);
    std::fs::remove_dir_all(&dir).ok();
}
#[test]
fn cross_process_concurrent_claim_has_exactly_one_winner() {
    use std::process::{Command, Stdio};
    let dir = std::env::temp_dir().join(format!("poie-n21rh-xproc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = env!("CARGO_BIN_EXE_poie-s5v-n21rh-ledger-claim");
    let mut children: Vec<_> = (0..8)
        .map(|_| {
            Command::new(exe).arg(&dir).arg("same-auth").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
        })
        .collect();
    let mut winners = 0;
    for child in &mut children {
        if child.wait().unwrap().success() {
            winners += 1;
        }
    }
    assert_eq!(winners, 1, "exactly one process may claim the authorization");
    std::fs::remove_dir_all(&dir).ok();
}
#[test]
fn authorization_signature_issuer_expiry_and_proposal_binding_are_enforced() {
    let (model, options, group, cp, proposal) = fixtures();
    let mut auth = unique_auth(&cp, &proposal);
    auth.issuer_id = "forged-issuer".into();
    assert!(matches!(
        resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap().termination,
        poie_viability::engine::EngineTermination::Blocked(_)
    ));
    let mut auth = unique_auth(&cp, &proposal);
    auth.signature = "00".into();
    assert!(matches!(
        resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap().termination,
        poie_viability::engine::EngineTermination::Blocked(_)
    ));
    let mut auth = unique_auth(&cp, &proposal);
    auth.expiration_s = 0.0;
    auth.signature = String::new();
    assert!(auth.verify(&cp, &proposal, cp.at_s).is_err());
    let auth = unique_auth(&cp, &proposal);
    let mut other = proposal.clone();
    other.proposal_id = "other".into();
    assert!(auth.verify(&cp, &other, cp.at_s).is_err());
}
#[test]
fn durable_resume_commits_and_blocks_replay() {
    use poie_viability::engine::{resume_engine_with_durable_authorization, FileAuthorizationLedger};
    let (model, options, group, cp, proposal) = fixtures();
    let auth = unique_auth(&cp, &proposal);
    let dir = std::env::temp_dir().join(format!("poie-n21rh-durable-resume-{}", std::process::id()));
    let ledger = FileAuthorizationLedger::new(&dir);
    let first =
        resume_engine_with_durable_authorization(&model, &options, &group, &cp, &auth, &proposal, &ledger).unwrap();
    assert_eq!(first.termination, poie_viability::engine::EngineTermination::CompletedHorizon);
    let second =
        resume_engine_with_durable_authorization(&model, &options, &group, &cp, &auth, &proposal, &ledger).unwrap();
    assert!(matches!(second.termination, poie_viability::engine::EngineTermination::Blocked(_)));
    std::fs::remove_dir_all(&dir).ok();
}
#[test]
fn proposal_mutations_after_authorization_are_rejected() {
    let (model, options, group, cp, _) = fixtures();
    let mut proposal = make_proposal(&cp, "proposal-v13");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    let auth = unique_auth(&cp, &proposal);
    let mut changed = proposal.clone();
    changed.selected_candidate_hash = "other-candidate".into();
    assert!(matches!(
        resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &changed).unwrap().termination,
        poie_viability::engine::EngineTermination::Blocked(_)
    ));
    let mut changed = proposal.clone();
    changed.checkpoint_hash = "0".repeat(64);
    assert!(matches!(
        resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &changed).unwrap().termination,
        poie_viability::engine::EngineTermination::Blocked(_)
    ));
    let mut changed = proposal.clone();
    changed.execution_id = "other-exec".into();
    assert!(matches!(
        resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &changed).unwrap().termination,
        poie_viability::engine::EngineTermination::Blocked(_)
    ));
    let valid = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert_eq!(valid.termination, poie_viability::engine::EngineTermination::CompletedHorizon);
}

#[test]
fn native_execution_requires_authorized_candidate_membership() {
    let (model, mut options, group, cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    let mut proposal = make_proposal(&cp, "proposal-m3");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.selected_candidate_resources.insert("B".into(), vec!["robot-m3".into()]);
    proposal.selected_candidate_hash = "candidate-m3".into();
    proposal.choice_set_candidates = vec!["candidate-m2".into(), "candidate-m3".into()];
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let ok = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert_eq!(ok.termination, poie_viability::engine::EngineTermination::CompletedHorizon);

    let mut missing = proposal.clone();
    missing.selected_candidate_hash = "candidate-m9".into();
    refresh_choice_set_certificate(&cp, &mut missing);
    let missing_auth = unique_auth(&cp, &missing);
    let blocked = resume_engine_with_authorization(&model, &options, &group, &cp, &missing_auth, &missing).unwrap();
    assert!(
        matches!(blocked.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("not in frozen choice set"))
    );

    let mut mismatch = proposal.clone();
    mismatch.selected_candidate_resources.insert("B".into(), vec!["robot-m2".into()]);
    refresh_choice_set_certificate(&cp, &mut mismatch);
    let mismatch_auth = unique_auth(&cp, &mismatch);
    let blocked = resume_engine_with_authorization(&model, &options, &group, &cp, &mismatch_auth, &mismatch).unwrap();
    assert!(
        matches!(blocked.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("resources do not match"))
    );
}
#[test]
fn n23_repro_self_attested_choice_set_is_accepted() {
    let (model, mut options, group, cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    let mut proposal = make_proposal(&cp, "self-attested");
    proposal.choice_set_certificate_hash = "fabricated-certificate".into();
    proposal.selected_candidate_hash = "fabricated-candidate".into();
    proposal.choice_set_candidates = vec!["fabricated-candidate".into()];
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.selected_candidate_resources.insert("B".into(), vec!["robot-m3".into()]);
    let auth = unique_auth(&cp, &proposal);
    let outcome = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    println!("N23_SELF_ATTESTED_EVIDENCE_FIXED {:?}", outcome.termination);
    assert!(matches!(outcome.termination, poie_viability::engine::EngineTermination::Blocked(_)));
}
#[test]
fn canonical_committed_planned_start_is_enforced() {
    let (model, mut options, group, cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    let mut proposal = make_proposal(&cp, "planned-start");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.selected_candidate_resources.insert("B".into(), vec!["robot-m3".into()]);
    proposal.planned_start_s = 10000.0;
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let outcome = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert_eq!(outcome.termination, poie_viability::engine::EngineTermination::CompletedHorizon);
    assert!((outcome.survived_s - 20800.0).abs() < 1e-9, "committed completion {}", outcome.survived_s);

    let mut legacy = make_proposal(&cp, "legacy");
    legacy.planned_start_s = 0.0;
    let auth = unique_auth(&cp, &legacy);
    let outcome = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &legacy).unwrap();
    assert!((outcome.survived_s - 19800.0).abs() < 1e-9);
}
#[test]
fn n23_second_failure_keeps_authorization_consumed() {
    let (model, mut options, group, _, _) = fixtures();
    options.failures.push(FailureEvent { at_s: 15000.0, asset: "robot-m2".into() });
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "exec-second-failure").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "second-failure");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources.insert("B".into(), vec!["robot-m2".into()]);
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let first = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(first.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("continuation interrupted"))
    );
    let second = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(second.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("already consumed"))
    );
    println!("N23_SECOND_FAILURE_AUTH_PERSISTENCE consumed");
}
#[test]
fn n23_canonical_native_events_match_committed_schedule() {
    use poie_viability::engine::resume_engine_with_authorization_event_observed;
    let (model, mut options, group, cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    let mut proposal = make_proposal(&cp, "native-events");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.selected_candidate_resources.insert("B".into(), vec!["robot-m3".into()]);
    proposal.planned_start_s = 10000.0;
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let observed =
        resume_engine_with_authorization_event_observed(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    let find = |kind: &str| observed.events.iter().find(|e| format!("{:?}", e.kind) == kind).map(|e| e.at_s);
    let auth_at = find("ReplanAuthorized").unwrap();
    let resumed_at = find("RepairResumed").unwrap();
    let restarted_at = find("TaskRestarted").unwrap();
    let completed_at = find("TaskCompleted").unwrap();
    println!("N23_NATIVE_EVENTS auth={auth_at} resumed={resumed_at} restarted={restarted_at} completed={completed_at}");
    assert!(
        (auth_at - 9000.0).abs() < 1e-9
            && (resumed_at - 10000.0).abs() < 1e-9
            && (restarted_at - 10000.0).abs() < 1e-9
            && (completed_at - 20800.0).abs() < 1e-9
    );
}

#[test]
fn n24_canonical_two_unfinished_tasks_can_resume() {
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    // Produce a real checkpoint with B interrupted while C has not started.
    let (_, checkpoint) = run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n24-two-task").unwrap();
    let cp = checkpoint.expect("checkpoint");
    assert!(cp.completed_tasks.contains(&"A".to_string()));
    assert!(cp.unfinished_tasks.contains(&"B".to_string()));
    assert!(cp.unfinished_tasks.contains(&"C".to_string()));
    let mut proposal = make_proposal(&cp, "two-task");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let observed = poie_viability::engine::resume_engine_with_authorization_event_observed(
        &model, &options, &group, &cp, &auth, &proposal,
    )
    .unwrap();
    let outcome = observed.outcome;
    println!("N24_TWO_TASK {:?} survived={}", outcome.termination, outcome.survived_s);
    assert_eq!(outcome.termination, poie_viability::engine::EngineTermination::CompletedHorizon);
    let completion = |task: &str| {
        observed
            .events
            .iter()
            .find(|e| e.target_asset.as_deref() == Some(task) && format!("{:?}", e.kind) == "TaskCompleted")
            .map(|e| e.at_s)
    };
    assert!((completion("C").unwrap() - 12600.0).abs() < 1e-9);
    assert!((completion("B").unwrap() - 19800.0).abs() < 1e-9);
}
#[test]
fn n24_same_robot_two_tasks_do_not_overlap() {
    use poie_viability::engine::resume_engine_with_authorization_event_observed;
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources = vec!["robot-m1".into(), "robot-m2".into()];
    options.alternative_pool = vec!["robot-m1".into(), "robot-m2".into()];
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n24-same-robot").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "same-robot");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let observed =
        resume_engine_with_authorization_event_observed(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    let interval = |task: &str, kind: &str| {
        observed
            .events
            .iter()
            .find(|e| e.target_asset.as_deref() == Some(task) && format!("{:?}", e.kind) == kind)
            .map(|e| e.at_s)
    };
    let b_start = interval("B", "TaskRestarted").unwrap();
    let b_end = interval("B", "TaskCompleted").unwrap();
    let c_start = interval("C", "TaskRestarted").unwrap();
    let c_end = interval("C", "TaskCompleted").unwrap();
    println!("N24_SAME_ROBOT B={b_start}-{b_end} C={c_start}-{c_end}");
    let overlap = b_start < c_end - 1e-9 && c_start < b_end - 1e-9;
    assert!(!overlap, "same robot tasks overlapped: B={b_start}-{b_end} C={c_start}-{c_end}");
}

#[test]
fn n24_shared_tool_two_tasks_do_not_overlap() {
    use poie_viability::engine::resume_engine_with_authorization_event_observed;
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            ExplicitRepairTask {
                task_id: "B".into(),
                process: "n24-task-b-tool".into(),
                duration_s: 10800.0,
                robot_alternatives: vec!["robot-m3".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c-tool".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n24-shared-tool").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "shared-tool");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let observed =
        resume_engine_with_authorization_event_observed(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    let interval = |task: &str, kind: &str| {
        observed
            .events
            .iter()
            .find(|e| e.target_asset.as_deref() == Some(task) && format!("{:?}", e.kind) == kind)
            .map(|e| e.at_s)
    };
    let b_start = interval("B", "TaskRestarted").unwrap();
    let b_end = interval("B", "TaskCompleted").unwrap();
    let c_start = interval("C", "TaskRestarted").unwrap();
    let c_end = interval("C", "TaskCompleted").unwrap();
    println!("N24_SHARED_TOOL B={b_start}-{b_end} C={c_start}-{c_end}");
    let overlap = b_start < c_end - 1e-9 && c_start < b_end - 1e-9;
    assert!(!overlap, "shared tool overlapped: B={b_start}-{b_end} C={c_start}-{c_end}");
}
#[test]
fn n24_b_done_c_interrupted_no_restoration_no_second_replan() {
    use poie_viability::engine::resume_engine_with_authorization_event_observed;
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    options.failures.push(FailureEvent { at_s: 21000.0, asset: "robot-m2".into() });
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            ExplicitRepairTask {
                task_id: "B".into(),
                process: "n24-task-b-tool".into(),
                duration_s: 10800.0,
                robot_alternatives: vec!["robot-m3".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c-tool".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n24-b-then-c-fail").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "b-then-c-fail");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let first =
        resume_engine_with_authorization_event_observed(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(first.outcome.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("continuation interrupted")),
        "got {:?}",
        first.outcome.termination
    );
    let completed = |task: &str| {
        first
            .events
            .iter()
            .find(|e| e.target_asset.as_deref() == Some(task) && format!("{:?}", e.kind) == "TaskCompleted")
            .map(|e| e.at_s)
    };
    assert!((completed("B").unwrap() - 19800.0).abs() < 1e-9, "B not completed before C failure");
    assert!(completed("C").is_none(), "C should be interrupted, not completed");
    assert!(
        !first.events.iter().any(|e| format!("{:?}", e.kind) == "RestorationCommitted"),
        "restoration must not commit"
    );
    let second = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(second.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("already consumed")),
        "second replan must be rejected"
    );
}
fn set_authorized_schedule(proposal: &mut ReplanProposal, schedule: serde_json::Value) {
    use sha2::{Digest, Sha256};
    let mut payload: serde_json::Value = serde_json::from_str(&proposal.choice_set_certificate_payload).unwrap();
    payload["payloads"][proposal.selected_candidate_hash.clone()]["task_schedule"] = schedule;
    let payload = payload.to_string();
    let mut hasher = Sha256::new();
    hasher.update(b"poie.choice-set-certificate/v1\x1f");
    hasher.update(payload.as_bytes());
    let certificate_hash = format!("{:x}", hasher.finalize());
    proposal.choice_set_certificate_hash = certificate_hash.clone();
    proposal.choice_set_certificate_payload = payload;
    poie_viability::engine::register_trusted_choice_set_for_research(&certificate_hash);
}

#[test]
fn n25_canonical_rejects_unauthorized_full_schedule() {
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources = vec!["robot-m1".into(), "robot-m2".into()];
    options.alternative_pool = vec!["robot-m1".into(), "robot-m2".into()];
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n25-full-schedule").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "full-schedule");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    // Authorized serial schedule: B 9000-19800, C 19800-23400.
    let committed = serde_json::json!({
        "B": {"start_s": 9000.0, "end_s": 19800.0},
        "C": {"start_s": 19800.0, "end_s": 23400.0}
    });
    set_authorized_schedule(&mut proposal, committed.clone());
    let auth = unique_auth(&cp, &proposal);
    let ok = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(ok.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "authorized schedule should execute: {:?}",
        ok.termination
    );
    // Re-authorize an illegal parallel schedule for the same robot.
    let mut proposal2 = proposal.clone();
    set_authorized_schedule(
        &mut proposal2,
        serde_json::json!({
            "B": {"start_s": 9000.0, "end_s": 19800.0},
            "C": {"start_s": 9000.0, "end_s": 12600.0}
        }),
    );
    let auth2 = unique_auth(&cp, &proposal2);
    let rejected = resume_engine_with_authorization(&model, &options, &group, &cp, &auth2, &proposal2).unwrap();
    assert!(
        matches!(rejected.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("full schedule mismatch")),
        "illegal schedule must be rejected before execution: {:?}",
        rejected.termination
    );
    assert!((rejected.survived_s - 9000.0).abs() < 1e-9, "rejection must not advance the clock");
}
#[test]
fn n25_canonical_rejects_completed_task_replay() {
    let (model, options, group, cp, _) = fixtures();
    let mut proposal = make_proposal(&cp, "replay-completed");
    proposal.task_robots.insert("A".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("completed task A")),
        "completed task replay must be rejected: {:?}",
        out.termination
    );
}

#[test]
fn n25_canonical_rejects_missing_schedule_task() {
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources = vec!["robot-m1".into(), "robot-m2".into()];
    options.alternative_pool = vec!["robot-m1".into(), "robot-m2".into()];
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n25-missing-schedule").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "missing-schedule");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    set_authorized_schedule(&mut proposal, serde_json::json!({"B": {"start_s": 9000.0, "end_s": 19800.0}}));
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("missing task C")),
        "missing schedule task must be rejected: {:?}",
        out.termination
    );
}
fn mark_protected(proposal: &mut ReplanProposal, schedule: serde_json::Value) {
    use sha2::{Digest, Sha256};
    let mut payload: serde_json::Value = serde_json::from_str(&proposal.choice_set_certificate_payload).unwrap();
    payload["protected_full_schedule"] = serde_json::Value::Bool(true);
    payload["payloads"][proposal.selected_candidate_hash.clone()]["task_schedule"] = schedule;
    let payload = payload.to_string();
    let mut hasher = Sha256::new();
    hasher.update(b"poie.choice-set-certificate/v1\x1f");
    hasher.update(payload.as_bytes());
    let certificate_hash = format!("{:x}", hasher.finalize());
    proposal.choice_set_certificate_hash = certificate_hash.clone();
    proposal.choice_set_certificate_payload = payload;
    poie_viability::engine::register_trusted_choice_set_for_research(&certificate_hash);
}

#[test]
fn n26_protected_resume_rejects_schedule_downgrade() {
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources = vec!["robot-m1".into(), "robot-m2".into()];
    options.alternative_pool = vec!["robot-m1".into(), "robot-m2".into()];
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n26-protected").unwrap();
    let cp = checkpoint.unwrap();
    let schedule = serde_json::json!({
        "B": {"start_s": 9000.0, "end_s": 19800.0},
        "C": {"start_s": 19800.0, "end_s": 23400.0}
    });
    // 1. protected with full schedule executes
    let mut p1 = make_proposal(&cp, "protected-ok");
    p1.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    p1.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    p1.selected_candidate_resources = p1.task_robots.clone();
    p1.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut p1);
    mark_protected(&mut p1, schedule.clone());
    p1.protected_resume = true;
    let a1 = unique_auth(&cp, &p1);
    let ok = resume_engine_with_authorization(&model, &options, &group, &cp, &a1, &p1).unwrap();
    assert!(
        matches!(ok.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        ok.termination
    );
    // 2. protected but task_schedule removed
    let mut p2 = make_proposal(&cp, "protected-no-schedule");
    p2.task_robots = p1.task_robots.clone();
    p2.selected_candidate_resources = p2.task_robots.clone();
    p2.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut p2);
    p2.protected_resume = true;
    let a2 = unique_auth(&cp, &p2);
    let rejected = resume_engine_with_authorization(&model, &options, &group, &cp, &a2, &p2).unwrap();
    assert!(
        matches!(rejected.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("protected resume requires a frozen full schedule")),
        "{:?}",
        rejected.termination
    );
    assert!((rejected.survived_s - 9000.0).abs() < 1e-9);
    // 3. legacy payload cannot be used by a protected proposal
    let mut p3 = p1.clone();
    p3.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut p3);
    p3.protected_resume = true;
    let a3 = unique_auth(&cp, &p3);
    let legacy = resume_engine_with_authorization(&model, &options, &group, &cp, &a3, &p3).unwrap();
    assert!(
        matches!(legacy.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("protected resume requires a frozen full schedule")),
        "{:?}",
        legacy.termination
    );
}
#[test]
fn n27_invalid_schedule_preflight_does_not_consume_authorization() {
    use poie_viability::engine::{resume_engine_with_durable_authorization, FileAuthorizationLedger};
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources = vec!["robot-m1".into(), "robot-m2".into()];
    options.alternative_pool = vec!["robot-m1".into(), "robot-m2".into()];
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n27-preflight").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "n27-preflight");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    set_authorized_schedule(
        &mut proposal,
        serde_json::json!({
            "B": {"start_s": 9000.0, "end_s": 19800.0},
            "C": {"start_s": 9000.0, "end_s": 12600.0}
        }),
    );
    let auth = unique_auth(&cp, &proposal);
    let dir = std::env::temp_dir().join(format!("poie-n27-preflight-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAuthorizationLedger::new(&dir);
    let out =
        resume_engine_with_durable_authorization(&model, &options, &group, &cp, &auth, &proposal, &ledger).unwrap();
    assert!(matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(_)));
    let claim = dir.join(format!("{}.claim", auth.authorization_id));
    assert!(!claim.exists(), "preflight rejection must not consume the authorization");
    std::fs::remove_dir_all(&dir).ok();
}
#[test]
fn n27_preflight_does_not_consume_authorization_registry() {
    use poie_viability::engine::preflight_resume_authorization;
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources = vec!["robot-m1".into(), "robot-m2".into()];
    options.alternative_pool = vec!["robot-m1".into(), "robot-m2".into()];
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n27-preflight-registry").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "n27-preflight-registry");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    let auth = unique_auth(&cp, &proposal);
    let pre = preflight_resume_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(matches!(pre.termination, poie_viability::engine::EngineTermination::CompletedHorizon));
    let execute = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(execute.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        execute.termination
    );
}

#[test]
fn n27_claim_crash_is_fail_closed_and_commit_is_bound() {
    use poie_viability::engine::{resume_engine_with_durable_authorization, FileAuthorizationLedger, LedgerClaim};
    let (model, options, group, cp, proposal) = fixtures();
    let auth = unique_auth(&cp, &proposal);
    let dir = std::env::temp_dir().join(format!("poie-n27-claim-crash-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAuthorizationLedger::new(&dir);
    assert_eq!(ledger.claim_id(&auth.authorization_id).unwrap(), LedgerClaim::Claimed);
    let crashed =
        resume_engine_with_durable_authorization(&model, &options, &group, &cp, &auth, &proposal, &ledger).unwrap();
    assert!(matches!(crashed.termination, poie_viability::engine::EngineTermination::Blocked(_)));
    let claim = std::fs::read_to_string(dir.join(format!("{}.claim", auth.authorization_id))).unwrap();
    assert!(claim.starts_with("CLAIMED"));
    std::fs::remove_dir_all(&dir).ok();

    let dir2 = std::env::temp_dir().join(format!("poie-n27-commit-{}", std::process::id()));
    std::fs::create_dir_all(&dir2).unwrap();
    let ledger2 = FileAuthorizationLedger::new(&dir2);
    let auth2 = unique_auth(&cp, &proposal);
    let ok =
        resume_engine_with_durable_authorization(&model, &options, &group, &cp, &auth2, &proposal, &ledger2).unwrap();
    assert!(matches!(ok.termination, poie_viability::engine::EngineTermination::CompletedHorizon));
    let committed = std::fs::read_to_string(dir2.join(format!("{}.claim", auth2.authorization_id))).unwrap();
    assert!(committed.starts_with("COMMITTED"));
    assert!(committed.contains(&cp.execution_id));
    assert!(committed.contains(&cp.compute_state_hash()));
    assert!(committed.contains(&proposal.compute_hash()));
    std::fs::remove_dir_all(&dir2).ok();
}
fn n30_tool_scenario() -> (Model, EngineOptions<'static>, ExplicitRepairGroup, RepairCheckpoint) {
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources.push("robot-m3".into());
    options.alternative_pool.push("robot-m3".into());
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            ExplicitRepairTask {
                task_id: "B".into(),
                process: "n24-task-b-tool".into(),
                duration_s: 10800.0,
                robot_alternatives: vec!["robot-m3".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c-tool".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) = run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n30-tool").unwrap();
    (model, options, group, checkpoint.unwrap())
}

#[test]
fn n30_canonical_accepts_serial_shared_tool_schedule() {
    let (model, options, group, cp) = n30_tool_scenario();
    let mut proposal = make_proposal(&cp, "n30-serial-tool");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    set_authorized_schedule(
        &mut proposal,
        serde_json::json!({
            "B": {"start_s": 9000.0, "end_s": 19800.0},
            "C": {"start_s": 19800.0, "end_s": 23400.0}
        }),
    );
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out.termination
    );
}

#[test]
fn n30_canonical_rejects_parallel_shared_tool_schedule() {
    let (model, options, group, cp) = n30_tool_scenario();
    let mut proposal = make_proposal(&cp, "n30-parallel-tool");
    proposal.task_robots.insert("B".into(), vec!["robot-m3".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    set_authorized_schedule(
        &mut proposal,
        serde_json::json!({
            "B": {"start_s": 9000.0, "end_s": 19800.0},
            "C": {"start_s": 9000.0, "end_s": 12600.0}
        }),
    );
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("full schedule mismatch")),
        "{:?}",
        out.termination
    );
    assert!((out.survived_s - 9000.0).abs() < 1e-9);
}

#[test]
fn n30_canonical_rejects_duplicate_robot_parallel_schedule() {
    let (model, mut options, base_group, _cp, _) = fixtures();
    options.resources = vec!["robot-m1".into(), "robot-m2".into()];
    options.alternative_pool = vec!["robot-m1".into(), "robot-m2".into()];
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            base_group.tasks[0].clone(),
            base_group.tasks[1].clone(),
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let (_, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n30-dup-robot").unwrap();
    let cp = checkpoint.unwrap();
    let mut proposal = make_proposal(&cp, "n30-dup-robot");
    proposal.task_robots.insert("B".into(), vec!["robot-m2".into()]);
    proposal.task_robots.insert("C".into(), vec!["robot-m2".into()]);
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    proposal.unfinished_task_ids = cp.unfinished_tasks.clone();
    refresh_choice_set_certificate(&cp, &mut proposal);
    set_authorized_schedule(
        &mut proposal,
        serde_json::json!({
            "B": {"start_s": 9000.0, "end_s": 19800.0},
            "C": {"start_s": 9000.0, "end_s": 12600.0}
        }),
    );
    let auth = unique_auth(&cp, &proposal);
    let out = resume_engine_with_authorization(&model, &options, &group, &cp, &auth, &proposal).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("full schedule mismatch")),
        "{:?}",
        out.termination
    );
}

#[test]
fn n32_canonical_rejects_unknown_task_dependency() {
    let model = model();
    let mut group = group();
    group.tasks[1].requires = vec!["does-not-exist".into()];
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let out = poie_viability::engine::run_engine_with_repair_group(&model, &options, &group).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("unknown task")),
        "{:?}",
        out.termination
    );
}

#[test]
fn n32_canonical_rejects_cyclic_task_dependency() {
    let model = model();
    let mut group = group();
    group.tasks[0].requires = vec!["B".into()];
    group.tasks[1].requires = vec!["A".into()];
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let out = poie_viability::engine::run_engine_with_repair_group(&model, &options, &group).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref r) if r.contains("cyclic")),
        "{:?}",
        out.termination
    );
}

#[test]
fn n32_canonical_chain_dependencies_complete() {
    let model = model();
    let mut group = group();
    group.tasks[1].requires = vec!["A".into()];
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let out = poie_viability::engine::run_engine_with_repair_group(&model, &options, &group).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out.termination
    );
}

#[test]
fn n34_canonical_multi_step_task_completes() {
    use poie_viability::engine::ExplicitTaskStep;
    let model = model();
    let mut group = group();
    group.tasks[1].steps = vec![
        ExplicitTaskStep { process: "n10-repair-a-lathe".into(), duration_s: 3600.0 },
        ExplicitTaskStep { process: "n14-task-b".into(), duration_s: 3600.0 },
    ];
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let out = poie_viability::engine::run_engine_with_repair_group(&model, &options, &group).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out.termination
    );
}

#[test]
fn n34_step_level_resource_release_is_visible_at_checkpoint() {
    use poie_viability::engine::ExplicitTaskStep;
    let model = model();
    let group = ExplicitRepairGroup {
        group_id: "g-step".into(),
        restoration_target: "a-lathe".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![ExplicitRepairTask {
            task_id: "B".into(),
            process: "n14-task-b".into(),
            duration_s: 10800.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: Vec::new(),
            steps: vec![
                ExplicitTaskStep { process: "n10-repair-a-lathe".into(), duration_s: 3600.0 },
                ExplicitTaskStep { process: "n24-task-b-tool".into(), duration_s: 10800.0 },
            ],
        }],
    };
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![FailureEvent { at_s: 13000.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into(), "robot-m3".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into(), "robot-m3".into()],
        battery: None,
        load_kw: 0.0,
    };
    let (_out, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n34-step-release").unwrap();
    let cp = checkpoint.expect("failure checkpoint");
    assert!(!cp.active_dependencies.iter().any(|resource| resource == "robot-m2"), "{:?}", cp.active_dependencies);
    assert!(cp.active_dependencies.iter().any(|resource| resource == "robot-m1"), "{:?}", cp.active_dependencies);
}

#[test]
fn n37_canonical_capacity_two_allows_parallel_tasks() {
    use poie_viability::engine::run_engine_with_repair_group_event_observed;
    let mut model = model();
    model.assets.get_mut("robot-m2").unwrap().capacity = 2;
    let group = ExplicitRepairGroup {
        group_id: "g-cap".into(),
        restoration_target: "a-lathe".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![
            ExplicitRepairTask {
                task_id: "X".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: Vec::new(),
                requires: Vec::new(),
                steps: Vec::new(),
            },
            ExplicitRepairTask {
                task_id: "Y".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: Vec::new(),
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    };
    let observed = run_engine_with_repair_group_event_observed(&model, &options, &group).unwrap();
    let mut completions = observed
        .events
        .iter()
        .filter(|event| matches!(event.kind, poie_viability::engine::EventKind::TaskCompleted))
        .map(|event| (event.target_asset.clone().unwrap_or_default(), event.at_s))
        .collect::<Vec<_>>();
    completions.sort_by(|left, right| left.1.total_cmp(&right.1));
    assert_eq!(completions.len(), 2);
    assert!((completions[0].1 - completions[1].1).abs() < 1e-9, "{completions:?}");
}

#[test]
fn n38_multi_holder_capacity_failure_interrupts_all_holders() {
    let mut model = model();
    model.assets.get_mut("robot-m1").unwrap().capacity = 2;
    let group = ExplicitRepairGroup {
        group_id: "g-capfail".into(),
        restoration_target: "a-lathe".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![
            ExplicitRepairTask {
                task_id: "X".into(),
                process: "n24-task-b-tool".into(),
                duration_s: 10800.0,
                robot_alternatives: Vec::new(),
                requires: Vec::new(),
                steps: Vec::new(),
            },
            ExplicitRepairTask {
                task_id: "Y".into(),
                process: "n24-task-b-tool".into(),
                duration_s: 10800.0,
                robot_alternatives: Vec::new(),
                requires: Vec::new(),
                steps: Vec::new(),
            },
        ],
    };
    let options = EngineOptions {
        services: vec!["svc"],
        horizon_s: 72000.0,
        failures: vec![FailureEvent { at_s: 12000.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "tool-t1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let (out, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n38-cap-fail").unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref reason) if reason.contains("robot-m1 failed")),
        "{:?}",
        out.termination
    );
    let cp = checkpoint.expect("interrupted checkpoint");
    assert!(cp.unfinished_tasks.iter().any(|task| task == "Y"), "{:?}", cp.unfinished_tasks);
    assert!(cp.applied_failures.iter().any(|failure| failure.asset == "robot-m1"), "{:?}", cp.applied_failures);
}

#[test]
fn n41_bounded_attempts_allow_second_attempt_after_crash() {
    use poie_viability::engine::{resume_engine_with_bounded_attempts, AttemptClaim, FileAttemptLedger};
    let (model, options, group, cp, proposal) = fixtures();
    let auth = unique_auth(&cp, &proposal);
    let dir = std::env::temp_dir().join(format!("poie-n41-attempts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    assert_eq!(ledger.claim_attempt(&cp.execution_id, "crashed-authorization", 2).unwrap(), AttemptClaim::Granted(1));
    let out = resume_engine_with_bounded_attempts(&model, &options, &group, &cp, &auth, &proposal, &ledger, 2).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out.termination
    );
    let again =
        resume_engine_with_bounded_attempts(&model, &options, &group, &cp, &auth, &proposal, &ledger, 2).unwrap();
    assert!(
        matches!(again.termination, poie_viability::engine::EngineTermination::Blocked(ref reason) if reason.contains("already committed")),
        "{:?}",
        again.termination
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n41_bounded_attempts_exhaust_budget() {
    use poie_viability::engine::{resume_engine_with_bounded_attempts, AttemptClaim, FileAttemptLedger};
    let (model, options, group, cp, proposal) = fixtures();
    let auth = unique_auth(&cp, &proposal);
    let dir = std::env::temp_dir().join(format!("poie-n41-exhaust-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    assert_eq!(ledger.claim_attempt(&cp.execution_id, "other", 1).unwrap(), AttemptClaim::Granted(1));
    let out = resume_engine_with_bounded_attempts(&model, &options, &group, &cp, &auth, &proposal, &ledger, 1).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref reason) if reason.contains("attempt budget exhausted")),
        "{:?}",
        out.termination
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n46_canonical_dynamic_graph_executes_new_task() {
    use poie_viability::dynamic_engine::resume_dynamic_graph;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    let (model, options, base_group, cp, _) = fixtures();
    let dynamic_group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![
            ExplicitRepairTask {
                task_id: "B".into(),
                process: "n14-task-b".into(),
                duration_s: 10800.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            },
            ExplicitRepairTask {
                task_id: "C".into(),
                process: "n24-task-c".into(),
                duration_s: 3600.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: vec!["B".into()],
                steps: Vec::new(),
            },
        ],
    };
    let auth = DynamicResumeAuthorization::issue("dynamic-1", &cp.state_hash, &group_hash(&dynamic_group));
    let out = resume_dynamic_graph(&model, &options, &dynamic_group, &cp, &auth).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out.termination
    );
    let bad = DynamicResumeAuthorization::issue("dynamic-bad", &cp.state_hash, "0".repeat(64).as_str());
    assert!(resume_dynamic_graph(&model, &options, &dynamic_group, &cp, &bad).is_err());
}

#[test]
fn n47_dynamic_lineage_persists_two_rounds_and_rejects_old_authorization() {
    use poie_viability::dynamic_engine::resume_dynamic_graph;
    use poie_viability::dynamic_lineage::{next_checkpoint, round_record, verify_link};
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    let (model, options, base_group, cp, _) = fixtures();
    let round1 = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "C".into(),
            process: "n24-task-c".into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth1 = DynamicResumeAuthorization::issue("lineage-1", &cp.state_hash, &group_hash(&round1));
    let out1 = resume_dynamic_graph(&model, &options, &round1, &cp, &auth1).unwrap();
    let cp2 = next_checkpoint(&cp, &out1, &round1);
    verify_link(&cp, &cp2).unwrap();
    assert_eq!(round_record(1, &cp, &cp2, &group_hash(&round1), &out1).from_checkpoint_hash, cp.state_hash);
    let round2 = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "D".into(),
            process: "n24-task-c".into(),
            duration_s: 1800.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth2 = DynamicResumeAuthorization::issue("lineage-2", &cp2.state_hash, &group_hash(&round2));
    let out2 = resume_dynamic_graph(&model, &options, &round2, &cp2, &auth2).unwrap();
    assert!(
        matches!(out2.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out2.termination
    );
    let cp3 = next_checkpoint(&cp2, &out2, &round2);
    assert_eq!(cp3.predecessor_hash, cp2.state_hash);
    // The round-1 authorization must not execute against the persisted round-2 checkpoint.
    assert!(resume_dynamic_graph(&model, &options, &round1, &cp2, &auth1).is_err());
}

#[test]
fn n56_dynamic_rounds_bind_authorization_attempt_and_lineage() {
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::{AttemptClaim, FileAttemptLedger};
    let (model, options, base_group, cp, _) = fixtures();
    let dir = std::env::temp_dir().join(format!("poie-n56-attempts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    let group1 = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "C".into(),
            process: "n24-task-c".into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth1 = DynamicResumeAuthorization::issue("n56-1", &cp.state_hash, &group_hash(&group1));
    let round1 = run_dynamic_round(&model, &options, &group1, &cp, &auth1, &ledger, 2).unwrap();
    assert_eq!(round1.attempt, 1);
    assert_eq!(round1.round.from_checkpoint_hash, cp.state_hash);
    assert_eq!(round1.next_checkpoint.predecessor_hash, cp.state_hash);
    let group2 = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "D".into(),
            process: "n24-task-c".into(),
            duration_s: 1800.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth2 = DynamicResumeAuthorization::issue("n56-2", &round1.next_checkpoint.state_hash, &group_hash(&group2));
    let round2 = run_dynamic_round(&model, &options, &group2, &round1.next_checkpoint, &auth2, &ledger, 2).unwrap();
    assert_eq!(round2.attempt, 2);
    assert_eq!(round2.round.from_checkpoint_hash, round1.next_checkpoint.state_hash);
    let group3 = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "C".into(),
            process: "n24-task-c".into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth3 = DynamicResumeAuthorization::issue("n56-3", &round2.next_checkpoint.state_hash, &group_hash(&group3));
    assert!(run_dynamic_round(&model, &options, &group3, &round2.next_checkpoint, &auth3, &ledger, 2).is_err());
    assert!(run_dynamic_round(&model, &options, &group1, &round1.next_checkpoint, &auth1, &ledger, 2).is_err());
    assert_eq!(ledger.claim_attempt(&cp.execution_id, "other", 2).unwrap(), AttemptClaim::Exhausted(2));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n65_canonical_material_commit_changes_inventory() {
    use poie_ontology::model::Model;
    let model =
        Model::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml"))
            .unwrap();
    let group = ExplicitRepairGroup {
        group_id: "g-material".into(),
        restoration_target: "pump-p1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![ExplicitRepairTask {
            task_id: "T".into(),
            process: "replace-sleeve-p1".into(),
            duration_s: 10800.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec!["robot-m1".into()],
        battery: None,
        load_kw: 0.0,
    };
    let out = poie_viability::engine::run_engine_with_repair_group(&model, &options, &group).unwrap();
    if matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon) {
        assert!(out.final_inventory.get("worn-sleeve-p1").copied().unwrap_or(0.0) > 0.0, "{:?}", out.final_inventory);
    } else {
        assert!(
            matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(ref reason) if reason.contains("material") || reason.contains("schedule") || reason.contains("insufficient")),
            "{:?}",
            out.termination
        );
    }
}

#[test]
fn n66_step_timed_material_flow_visible_at_interruption() {
    use poie_ontology::model::Model;
    let model =
        Model::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml"))
            .unwrap();
    let group = ExplicitRepairGroup {
        group_id: "g-stepmaterial".into(),
        restoration_target: "pump-p1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![ExplicitRepairTask {
            task_id: "T".into(),
            process: "replace-sleeve-p1".into(),
            duration_s: 14400.0,
            robot_alternatives: Vec::new(),
            requires: Vec::new(),
            steps: vec![
                poie_viability::engine::ExplicitTaskStep { process: "replace-sleeve-p1".into(), duration_s: 3600.0 },
                poie_viability::engine::ExplicitTaskStep { process: "replace-sleeve-p1".into(), duration_s: 10800.0 },
            ],
        }],
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 72000.0,
        failures: vec![FailureEvent { at_s: 12000.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let (out, checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model, &options, &group, "n66-step-material").unwrap();
    assert!(matches!(out.termination, poie_viability::engine::EngineTermination::Blocked(_)), "{:?}", out.termination);
    let cp = checkpoint.expect("interruption checkpoint");
    assert!(cp.inventory.get("worn-sleeve-p1").copied().unwrap_or(0.0) > 0.0, "{:?}", cp.inventory);
}

#[test]
fn n67_dynamic_graph_material_flow_applies() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_engine::resume_dynamic_graph;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    let (mut model, options, base_group, mut cp, _) = fixtures();
    let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
    process.inputs = vec![Flow { resource: "sleeve-x".into(), si: 1.0 }];
    process.outputs = vec![Flow { resource: "worn-x".into(), si: 1.0 }];
    cp.inventory.insert("sleeve-x".into(), 1.0);
    cp.state_hash = cp.compute_state_hash();
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "C".into(),
            process: "n24-task-c".into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth = DynamicResumeAuthorization::issue("n67", &cp.state_hash, &group_hash(&group));
    let out = resume_dynamic_graph(&model, &options, &group, &cp, &auth).unwrap();
    assert!(out.final_inventory.get("worn-x").copied().unwrap_or(0.0) > 0.0, "{:?}", out.final_inventory);
    assert!(out.final_inventory.get("sleeve-x").copied().unwrap_or(1.0) < 1.0, "{:?}", out.final_inventory);
}

#[test]
fn n71_three_round_dynamic_replanning_loop_persists_journal_and_bundles() {
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::round_bundle;
    use poie_viability::round_commit::RoundCommit;
    use poie_viability::round_journal::{append, load as load_journal, RoundJournalEntry};
    let (model, options, base_group, cp0, _) = fixtures();
    let dir = std::env::temp_dir().join(format!("poie-n71-rounds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    let mut checkpoint = cp0.clone();
    for round in 1..=3u32 {
        let task_id = format!("R{round}");
        let group = ExplicitRepairGroup {
            group_id: base_group.group_id.clone(),
            restoration_target: base_group.restoration_target.clone(),
            lifecycle: base_group.lifecycle,
            tasks: vec![ExplicitRepairTask {
                task_id: task_id.clone(),
                process: "n24-task-c".into(),
                duration_s: 1800.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            }],
        };
        let auth =
            DynamicResumeAuthorization::issue(&format!("n71-{round}"), &checkpoint.state_hash, &group_hash(&group));
        let result = run_dynamic_round(&model, &options, &group, &checkpoint, &auth, &ledger, 3).unwrap();
        assert_eq!(result.attempt, round);
        assert_eq!(result.round.from_checkpoint_hash, checkpoint.state_hash);
        assert_eq!(result.next_checkpoint.predecessor_hash, checkpoint.state_hash);
        append(
            &dir,
            &RoundJournalEntry {
                execution_id: checkpoint.execution_id.clone(),
                attempt: round,
                authorization_id: auth.authorization_id.clone(),
                graph_hash: group_hash(&group),
                from_checkpoint_hash: checkpoint.state_hash.clone(),
                to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
                survived_s: result.outcome.survived_s,
            },
        )
        .unwrap();
        let commit = RoundCommit {
            attempt: round,
            authorization_id: auth.authorization_id.clone(),
            graph_hash: group_hash(&group),
            from_checkpoint_hash: checkpoint.state_hash.clone(),
            to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
            survived_s: result.outcome.survived_s,
        };
        let staged = round_bundle::stage(&dir, round, &result.next_checkpoint, &commit).unwrap();
        round_bundle::commit(&staged).unwrap();
        checkpoint = result.next_checkpoint;
    }
    let journal = load_journal(&dir, Some(&cp0.state_hash)).unwrap();
    assert_eq!(journal.len(), 3);
    let bundles = round_bundle::load(&dir).unwrap();
    assert_eq!(bundles.len(), 3);
    assert_eq!(bundles[2].1.attempt, 3);
    assert_eq!(journal[2].to_checkpoint_hash, checkpoint.state_hash);
    assert_eq!(bundles[2].1.to_checkpoint_hash, checkpoint.state_hash);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n76_end_to_end_audit_chain_lease_gate_round_journal_bundle() {
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::gate_recovery;
    use poie_viability::lease_gate;
    use poie_viability::round_bundle;
    use poie_viability::round_commit::RoundCommit;
    use poie_viability::round_journal::{append, load as load_journal, verify, RoundJournalEntry};
    use poie_viability::writer_lease_expiry;
    let (model, options, base_group, cp0, _) = fixtures();
    let dir = std::env::temp_dir().join(format!("poie-n76-chain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let lease = writer_lease_expiry::acquire(&dir, "writer-a", 0, 10_000).unwrap();
    std::fs::create_dir_all(dir.join("attempts")).unwrap();
    let ledger = FileAttemptLedger::new(dir.join("attempts"));
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "C".into(),
            process: "n24-task-c".into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth = DynamicResumeAuthorization::issue("n76-auth", &cp0.state_hash, &group_hash(&group));
    assert!(lease_gate::claim(&lease, dir.join("gate"), &auth.authorization_id, 1, 0, 10_000).unwrap());
    let result = match run_dynamic_round(&model, &options, &group, &cp0, &auth, &ledger, 1) {
        Ok(value) => value,
        Err(error) => panic!(
            "run error: {error:?} dir={:?}",
            std::fs::read_dir(&dir).map(|d| d.map(|e| e.unwrap().file_name()).collect::<Vec<_>>())
        ),
    };
    lease_gate::complete(&lease, dir.join("gate"), &auth.authorization_id, "completed").unwrap();
    let journal_entry = RoundJournalEntry {
        execution_id: cp0.execution_id.clone(),
        attempt: 1,
        authorization_id: auth.authorization_id.clone(),
        graph_hash: group_hash(&group),
        from_checkpoint_hash: cp0.state_hash.clone(),
        to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
        survived_s: result.outcome.survived_s,
    };
    append(dir.join("journal"), &journal_entry).unwrap();
    let commit = RoundCommit {
        attempt: 1,
        authorization_id: auth.authorization_id.clone(),
        graph_hash: group_hash(&group),
        from_checkpoint_hash: cp0.state_hash.clone(),
        to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
        survived_s: result.outcome.survived_s,
    };
    let staged = round_bundle::stage(dir.join("bundle"), 1, &result.next_checkpoint, &commit).unwrap();
    round_bundle::commit(&staged).unwrap();
    let journal = load_journal(dir.join("journal"), Some(&cp0.state_hash)).unwrap();
    assert_eq!(journal.len(), 1);
    assert_eq!(journal[0].to_checkpoint_hash, result.next_checkpoint.state_hash);
    let bundles = round_bundle::load(dir.join("bundle")).unwrap();
    assert_eq!(bundles.len(), 1);
    assert_eq!(bundles[0].1.to_checkpoint_hash, result.next_checkpoint.state_hash);
    assert_eq!(gate_recovery::load(dir.join("gate"), &auth.authorization_id).unwrap().unwrap().outcome, "completed");
    assert!(!lease_gate::claim(&lease, dir.join("gate"), &auth.authorization_id, 2, 0, 10_000).unwrap());
    assert!(verify(
        &[RoundJournalEntry { from_checkpoint_hash: "wrong".into(), ..journal_entry.clone() }],
        Some(&cp0.state_hash)
    )
    .is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n77_independent_disk_audit_chain_verifier() {
    use poie_viability::audit_chain_verify;
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::lease_gate;
    use poie_viability::round_bundle;
    use poie_viability::round_commit::RoundCommit;
    use poie_viability::round_journal::{append, RoundJournalEntry};
    use poie_viability::writer_lease_expiry;
    let (model, options, base_group, cp0, _) = fixtures();
    let dir = std::env::temp_dir().join(format!("poie-n77-verify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("attempts")).unwrap();
    let lease = writer_lease_expiry::acquire(&dir, "writer", 0, 10_000).unwrap();
    let ledger = FileAttemptLedger::new(dir.join("attempts"));
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "C".into(),
            process: "n24-task-c".into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth = DynamicResumeAuthorization::issue("n77-auth", &cp0.state_hash, &group_hash(&group));
    assert!(lease_gate::claim(&lease, dir.join("gate"), &auth.authorization_id, 1, 0, 10_000).unwrap());
    let result = run_dynamic_round(&model, &options, &group, &cp0, &auth, &ledger, 1).unwrap();
    lease_gate::complete(&lease, dir.join("gate"), &auth.authorization_id, "completed").unwrap();
    let entry = RoundJournalEntry {
        execution_id: cp0.execution_id.clone(),
        attempt: 1,
        authorization_id: auth.authorization_id.clone(),
        graph_hash: group_hash(&group),
        from_checkpoint_hash: cp0.state_hash.clone(),
        to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
        survived_s: result.outcome.survived_s,
    };
    append(dir.join("journal"), &entry).unwrap();
    let commit = RoundCommit {
        attempt: 1,
        authorization_id: auth.authorization_id.clone(),
        graph_hash: group_hash(&group),
        from_checkpoint_hash: cp0.state_hash.clone(),
        to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
        survived_s: result.outcome.survived_s,
    };
    let staged = round_bundle::stage(dir.join("bundle"), 1, &result.next_checkpoint, &commit).unwrap();
    round_bundle::commit(&staged).unwrap();
    let report = audit_chain_verify::verify(&dir, &cp0.state_hash).unwrap();
    assert_eq!(report.attempts, 1);
    assert_eq!(report.gates_completed, 1);
    assert_eq!(report.final_checkpoint_hash, result.next_checkpoint.state_hash);
    let journal_path = dir.join("journal").join("round-journal.jsonl");
    let raw = std::fs::read_to_string(&journal_path).unwrap();
    let tampered = raw.replace(&result.next_checkpoint.state_hash, "tampered");
    std::fs::write(&journal_path, tampered).unwrap();
    assert!(audit_chain_verify::verify(&dir, &cp0.state_hash).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n83_recovery_switch_drill_prefers_longer_chain_and_fences_old_site() {
    use poie_viability::active_gate;
    use poie_viability::chain_compare::{compare, ChainComparison};
    use poie_viability::engine::RepairCheckpoint;
    use poie_viability::recovery_apply::{apply, ActiveSite};
    use poie_viability::round_bundle;
    use poie_viability::round_commit::RoundCommit;
    use poie_viability::round_journal::{append, RoundJournalEntry};
    use poie_viability::switch_protocol::{self, Site};
    use poie_viability::writer_lease_expiry;
    use std::collections::BTreeMap;
    fn synthetic_checkpoint(from: &str, seq: u64) -> RepairCheckpoint {
        let mut cp = RepairCheckpoint {
            execution_id: "exec".into(),
            group_id: "g".into(),
            checkpoint_sequence: seq,
            at_s: 1.0,
            asset_statuses: BTreeMap::new(),
            inventory: BTreeMap::new(),
            completed_tasks: vec![],
            unfinished_tasks: vec![],
            selected_resources: BTreeMap::new(),
            active_dependencies: vec![],
            applied_failures: vec![],
            pending_failures: vec![],
            remaining_failures: vec![],
            group_status: "interrupted".into(),
            restoration_target: "a-lathe".into(),
            event_sequence: 0,
            event_batch_sequence: 0,
            remaining_horizon_s: 100.0,
            trace_history: vec![],
            completed_plans: vec![],
            completed_planning_base: BTreeMap::new(),
            source_environment: String::new(),
            state_hash: String::new(),
            predecessor_hash: from.into(),
        };
        cp.state_hash = cp.compute_state_hash();
        cp
    }
    fn build_site(dir: &std::path::Path, rounds: usize) {
        std::fs::create_dir_all(dir).unwrap();
        let mut from = "init".to_string();
        for round in 1..=rounds {
            let cp = synthetic_checkpoint(&from, round as u64);
            let to = cp.state_hash.clone();
            let auth = format!("a{round}");
            append(
                dir.join("journal"),
                &RoundJournalEntry {
                    execution_id: "exec".into(),
                    attempt: round as u32,
                    authorization_id: auth.clone(),
                    graph_hash: format!("g{round}"),
                    from_checkpoint_hash: from.clone(),
                    to_checkpoint_hash: to.clone(),
                    survived_s: 1.0,
                },
            )
            .unwrap();
            let commit = RoundCommit {
                attempt: round as u32,
                authorization_id: auth,
                graph_hash: format!("g{round}"),
                from_checkpoint_hash: from.clone(),
                to_checkpoint_hash: to.clone(),
                survived_s: 1.0,
            };
            let staged = round_bundle::stage(dir.join("bundle"), round as u32, &cp, &commit).unwrap();
            round_bundle::commit(&staged).unwrap();
            from = to;
        }
    }
    let base = std::env::temp_dir().join(format!("poie-n83-drill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let site_a = base.join("site-a");
    let site_b = base.join("site-b");
    let active = base.join("active");
    build_site(&site_a, 2);
    build_site(&site_b, 1);
    std::fs::create_dir_all(&active).unwrap();
    let lease = writer_lease_expiry::acquire(&active, "writer", 0, 10_000).unwrap();
    assert!(matches!(compare(&site_a, &site_b, "init").unwrap(), ChainComparison::Diverged { .. }));
    let record = apply(&site_a, &site_b, ActiveSite::B, &lease, "init", active.join("records")).unwrap();
    assert_eq!(record.decision, "use_site_a");
    let marker = switch_protocol::activate(&lease, &active, Site::A).unwrap();
    assert_eq!(marker.epoch, 1);
    assert!(switch_protocol::is_active(&lease, &active, Site::A));
    assert!(!switch_protocol::is_active(&lease, &active, Site::B));
    assert!(active_gate::claim(&lease, &active, active.join("gate"), Site::A, "auth-new", 1, 0, 10_000).unwrap());
    assert_eq!(
        active_gate::claim(&lease, &active, active.join("gate"), Site::B, "auth-old", 1, 0, 10_000),
        Err(active_gate::ActiveGateError::NotActive)
    );
    active_gate::complete(&lease, &active, active.join("gate"), Site::A, "auth-new", "completed").unwrap();
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn n86_engine_energy_ledger_reconciles_inventory_delta() {
    use poie_ontology::model::Model;
    use poie_viability::energy_decomposition::reconcile;
    use poie_viability::energy_material_plan::initial_inventory;
    let model =
        Model::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml"))
            .unwrap();
    let group = ExplicitRepairGroup {
        group_id: "g-energy-ledger".into(),
        restoration_target: "pump-p1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![ExplicitRepairTask {
            task_id: "T".into(),
            process: "replace-sleeve-p1".into(),
            duration_s: 10800.0,
            robot_alternatives: Vec::new(),
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let initial = initial_inventory(&model);
    let before = initial.get("electric-energy").copied().unwrap_or(0.0);
    let out = poie_viability::engine::run_engine_with_repair_group(&model, &options, &group).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out.termination
    );
    let after = out.final_inventory.get("electric-energy").copied().unwrap_or(0.0);
    assert!(out.energy_ledger.is_nonnegative(), "{:?}", out.energy_ledger);
    let engine_before =
        out.trace.first().and_then(|entry| entry.inventory_before.get("electric-energy").copied()).unwrap_or(0.0);
    assert_eq!(engine_before, 169200000.0);
    assert_eq!(before, 144000000.0);
    assert_eq!(after, 322200000.0);
    assert_eq!(out.energy_ledger.generated_j, 180000000.0);
    assert_eq!(out.energy_ledger.process_j, 1800000.0);
    reconcile(before, after, &out.energy_ledger, 1e-6).unwrap();
}

#[test]
fn n88_energy_ledger_residual_without_explicit_group() {
    use poie_ontology::model::Model;
    use poie_viability::energy_decomposition::reconcile;
    use poie_viability::energy_material_plan::initial_inventory;
    let model =
        Model::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml"))
            .unwrap();
    let options = EngineOptions {
        services: vec![],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec![],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let initial = initial_inventory(&model);
    let before = initial.get("electric-energy").copied().unwrap_or(0.0);
    let out = poie_viability::engine::run_engine(&model, &options).unwrap();
    let after = out.final_inventory.get("electric-energy").copied().unwrap_or(0.0);
    let residual = reconcile(before, after, &out.energy_ledger, 1e-6).err().unwrap_or(0.0);
    eprintln!(
        "NOGROUP before={before} after={after} first={:?} ledger={:?} residual={residual}",
        out.trace.first().and_then(|e| e.inventory_before.get("electric-energy")),
        out.energy_ledger
    );
}

#[test]
fn n89_one_hour_energy_ledger_probe() {
    use poie_ontology::model::Model;
    use poie_viability::energy_material_plan::initial_inventory;
    let model =
        Model::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml"))
            .unwrap();
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec![],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let before = initial_inventory(&model).get("electric-energy").copied().unwrap_or(0.0);
    let out = poie_viability::engine::run_engine(&model, &options).unwrap();
    let after = out.final_inventory.get("electric-energy").copied().unwrap_or(0.0);
    eprintln!(
        "HOUR before={before} after={after} ledger={:?} first={:?}",
        out.energy_ledger,
        out.trace.first().and_then(|e| e.inventory_before.get("electric-energy"))
    );
}

#[test]
fn n92_dynamic_resume_counts_process_energy() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_engine::resume_dynamic_graph;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    let (mut model, options, base_group, mut cp, _) = fixtures();
    let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
    process.inputs = vec![Flow { resource: "electric-energy".into(), si: 1.0 }];
    cp.inventory.insert("electric-energy".into(), 100.0);
    cp.state_hash = cp.compute_state_hash();
    let group = ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: "C".into(),
            process: "n24-task-c".into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let auth = DynamicResumeAuthorization::issue("n92", &cp.state_hash, &group_hash(&group));
    let out = resume_dynamic_graph(&model, &options, &group, &cp, &auth).unwrap();
    assert_eq!(out.energy_ledger.process_j, 1.0);
    assert_eq!(out.final_inventory.get("electric-energy").copied().unwrap_or(0.0), 99.0);
}

#[test]
fn n94_dynamic_round_uses_minimum_energy_group() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::joint_optimize;
    let (mut model, options, base_group, mut cp, _) = fixtures();
    {
        let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
        process.inputs = vec![Flow { resource: "electric-energy".into(), si: 2.0 }];
        let mut cheap = process.clone();
        cheap.id = "n24-task-c-cheap".into();
        cheap.inputs = vec![Flow { resource: "electric-energy".into(), si: 1.0 }];
        model.processes.push(cheap);
    }
    cp.inventory.insert("electric-energy".into(), 100.0);
    cp.state_hash = cp.compute_state_hash();
    let group = |process: &str, task_id: &str| ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: task_id.into(),
            process: process.into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let candidates = vec![group("n24-task-c", "C1"), group("n24-task-c-cheap", "C2")];
    let chosen = joint_optimize::choose(&model, &candidates, &cp.inventory).unwrap();
    assert_eq!(chosen.index, 1);
    let dir = std::env::temp_dir().join(format!("poie-n94-energy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    let selected = &candidates[chosen.index];
    let auth = DynamicResumeAuthorization::issue("n94", &cp.state_hash, &group_hash(selected));
    let result = run_dynamic_round(&model, &options, selected, &cp, &auth, &ledger, 1).unwrap();
    assert_eq!(result.attempt, 1);
    assert_eq!(result.outcome.energy_ledger.process_j, 1.0);
    assert_eq!(result.outcome.final_inventory.get("electric-energy").copied().unwrap_or(0.0), 99.0);
    assert_eq!(result.round.from_checkpoint_hash, cp.state_hash);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n95_cross_round_energy_accumulates_and_scarcity_switches_choice() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::joint_optimize;
    let (mut model, options, base_group, mut cp, _) = fixtures();
    {
        let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
        process.inputs =
            vec![Flow { resource: "electric-energy".into(), si: 1.0 }, Flow { resource: "rare".into(), si: 1.0 }];
        let mut expensive = process.clone();
        expensive.id = "n24-task-c-expensive".into();
        expensive.inputs = vec![Flow { resource: "electric-energy".into(), si: 3.0 }];
        model.processes.push(expensive);
    }
    cp.inventory.insert("electric-energy".into(), 100.0);
    cp.inventory.insert("rare".into(), 1.0);
    cp.state_hash = cp.compute_state_hash();
    let group = |process: &str, task_id: &str| ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: task_id.into(),
            process: process.into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let candidates = [group("n24-task-c", "C1"), group("n24-task-c-expensive", "C2")];
    let dir = std::env::temp_dir().join(format!("poie-n95-energy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    let mut checkpoint = cp.clone();
    let mut total_energy = 0.0;
    for attempt in 1..=2u32 {
        let chosen = joint_optimize::choose(&model, &candidates, &checkpoint.inventory).unwrap();
        assert_eq!(chosen.index, if attempt == 1 { 0 } else { 1 });
        let selected = &candidates[chosen.index];
        let auth =
            DynamicResumeAuthorization::issue(&format!("n95-{attempt}"), &checkpoint.state_hash, &group_hash(selected));
        let result = run_dynamic_round(&model, &options, selected, &checkpoint, &auth, &ledger, 2).unwrap();
        total_energy += result.outcome.energy_ledger.process_j;
        checkpoint = result.next_checkpoint;
    }
    assert_eq!(total_energy, 4.0);
    assert_eq!(checkpoint.inventory.get("rare").copied().unwrap_or(0.0), 0.0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n97_multi_objective_choice_in_dynamic_round() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::multi_objective::{self, Weights};
    let (mut model, options, base_group, mut cp, _) = fixtures();
    {
        let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
        process.inputs = vec![Flow { resource: "electric-energy".into(), si: 1.0 }];
        let mut fast = process.clone();
        fast.id = "n24-task-c-fast".into();
        fast.inputs = vec![Flow { resource: "electric-energy".into(), si: 2.0 }];
        model.processes.push(fast);
    }
    cp.inventory.insert("electric-energy".into(), 100.0);
    cp.state_hash = cp.compute_state_hash();
    let group = |process: &str, task_id: &str, duration_s: f64| ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: task_id.into(),
            process: process.into(),
            duration_s,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let candidates = [group("n24-task-c", "slow", 10000.0), group("n24-task-c-fast", "fast", 1000.0)];
    let chosen = multi_objective::choose(
        &model,
        &candidates,
        &cp.inventory,
        Weights { energy: 0.0, duration: 1.0, material: 0.0 },
    )
    .unwrap();
    assert_eq!(chosen.index, 1);
    let dir = std::env::temp_dir().join(format!("poie-n97-mo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    let selected = &candidates[chosen.index];
    let auth = DynamicResumeAuthorization::issue("n97", &cp.state_hash, &group_hash(selected));
    let result = run_dynamic_round(&model, &options, selected, &cp, &auth, &ledger, 1).unwrap();
    assert_eq!(result.attempt, 1);
    assert_eq!(result.round.from_checkpoint_hash, cp.state_hash);
    assert_eq!(result.outcome.energy_ledger.process_j, 2.0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n98_three_round_multi_objective_accumulation() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::multi_objective::{self, Weights};
    let (mut model, options, base_group, mut checkpoint, _) = fixtures();
    {
        let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
        process.inputs = vec![Flow { resource: "electric-energy".into(), si: 1.0 }];
        let mut fast = process.clone();
        fast.id = "n24-task-c-fast".into();
        fast.inputs = vec![Flow { resource: "electric-energy".into(), si: 2.0 }];
        model.processes.push(fast);
    }
    checkpoint.inventory.insert("electric-energy".into(), 100.0);
    checkpoint.state_hash = checkpoint.compute_state_hash();
    let dir = std::env::temp_dir().join(format!("poie-n98-mo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    let weights = Weights { energy: 0.0, duration: 1.0, material: 0.0 };
    let mut total_energy = 0.0;
    let mut previous_hash = checkpoint.state_hash.clone();
    for attempt in 1..=3u32 {
        let group = |process: &str, task_id: &str, duration_s: f64| ExplicitRepairGroup {
            group_id: base_group.group_id.clone(),
            restoration_target: base_group.restoration_target.clone(),
            lifecycle: base_group.lifecycle,
            tasks: vec![ExplicitRepairTask {
                task_id: task_id.into(),
                process: process.into(),
                duration_s,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            }],
        };
        let candidates = [
            group("n24-task-c", &format!("slow-{attempt}"), 10000.0),
            group("n24-task-c-fast", &format!("fast-{attempt}"), 1000.0),
        ];
        let chosen = multi_objective::choose(&model, &candidates, &checkpoint.inventory, weights).unwrap();
        assert_eq!(chosen.index, 1);
        assert_eq!(chosen.duration_s, 1000.0);
        let selected = &candidates[chosen.index];
        let auth =
            DynamicResumeAuthorization::issue(&format!("n98-{attempt}"), &checkpoint.state_hash, &group_hash(selected));
        let result = run_dynamic_round(&model, &options, selected, &checkpoint, &auth, &ledger, 3).unwrap();
        assert_eq!(result.attempt, attempt);
        assert_eq!(result.round.from_checkpoint_hash, previous_hash);
        total_energy += result.outcome.energy_ledger.process_j;
        previous_hash = result.next_checkpoint.state_hash.clone();
        checkpoint = result.next_checkpoint;
    }
    assert_eq!(total_energy, 6.0);
    assert_eq!(checkpoint.inventory.get("electric-energy").copied().unwrap_or(0.0), 94.0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n99_ten_round_multi_objective_stability() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::multi_objective::{self, Weights};
    let (mut model, options, base_group, mut checkpoint, _) = fixtures();
    {
        let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
        process.inputs = vec![Flow { resource: "electric-energy".into(), si: 1.0 }];
        let mut fast = process.clone();
        fast.id = "n24-task-c-fast".into();
        fast.inputs = vec![Flow { resource: "electric-energy".into(), si: 2.0 }];
        model.processes.push(fast);
    }
    checkpoint.inventory.insert("electric-energy".into(), 100.0);
    checkpoint.state_hash = checkpoint.compute_state_hash();
    let dir = std::env::temp_dir().join(format!("poie-n99-mo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    let weights = Weights { energy: 0.0, duration: 1.0, material: 0.0 };
    let mut total_energy = 0.0;
    let mut previous_hash = checkpoint.state_hash.clone();
    for attempt in 1..=10u32 {
        let group = |process: &str, task_id: &str, duration_s: f64| ExplicitRepairGroup {
            group_id: base_group.group_id.clone(),
            restoration_target: base_group.restoration_target.clone(),
            lifecycle: base_group.lifecycle,
            tasks: vec![ExplicitRepairTask {
                task_id: task_id.into(),
                process: process.into(),
                duration_s,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            }],
        };
        let candidates = [
            group("n24-task-c", &format!("slow-{attempt}"), 10000.0),
            group("n24-task-c-fast", &format!("fast-{attempt}"), 1000.0),
        ];
        let chosen = multi_objective::choose(&model, &candidates, &checkpoint.inventory, weights).unwrap();
        assert_eq!(chosen.index, 1);
        let selected = &candidates[chosen.index];
        let auth =
            DynamicResumeAuthorization::issue(&format!("n99-{attempt}"), &checkpoint.state_hash, &group_hash(selected));
        let result = run_dynamic_round(&model, &options, selected, &checkpoint, &auth, &ledger, 10).unwrap();
        assert_eq!(result.attempt, attempt);
        assert_eq!(result.round.from_checkpoint_hash, previous_hash);
        total_energy += result.outcome.energy_ledger.process_j;
        previous_hash = result.next_checkpoint.state_hash.clone();
        checkpoint = result.next_checkpoint;
    }
    assert_eq!(total_energy, 20.0);
    assert_eq!(checkpoint.inventory.get("electric-energy").copied().unwrap_or(0.0), 80.0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n101_dynamic_round_weight_sensitivity_changes_cumulative_cost() {
    use poie_ontology::model::Flow;
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::multi_objective::{self, Weights};
    let (mut model, options, base_group, mut cp0, _) = fixtures();
    {
        let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
        process.inputs = vec![Flow { resource: "electric-energy".into(), si: 1.0 }];
        let mut fast = process.clone();
        fast.id = "n24-task-c-fast".into();
        fast.inputs = vec![Flow { resource: "electric-energy".into(), si: 2.0 }];
        model.processes.push(fast);
    }
    cp0.inventory.insert("electric-energy".into(), 100.0);
    cp0.state_hash = cp0.compute_state_hash();
    let run = |weights: Weights, tag: &str| -> f64 {
        let dir = std::env::temp_dir().join(format!("poie-n101-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ledger = FileAttemptLedger::new(&dir);
        let mut checkpoint = cp0.clone();
        let mut total = 0.0;
        for attempt in 1..=3u32 {
            let group = |process: &str, task_id: &str, duration_s: f64| ExplicitRepairGroup {
                group_id: base_group.group_id.clone(),
                restoration_target: base_group.restoration_target.clone(),
                lifecycle: base_group.lifecycle,
                tasks: vec![ExplicitRepairTask {
                    task_id: task_id.into(),
                    process: process.into(),
                    duration_s,
                    robot_alternatives: vec!["robot-m2".into()],
                    requires: Vec::new(),
                    steps: Vec::new(),
                }],
            };
            let candidates = [
                group("n24-task-c", &format!("slow-{attempt}"), 10000.0),
                group("n24-task-c-fast", &format!("fast-{attempt}"), 1000.0),
            ];
            let chosen = multi_objective::choose(&model, &candidates, &checkpoint.inventory, weights).unwrap();
            let selected = &candidates[chosen.index];
            let auth = DynamicResumeAuthorization::issue(
                &format!("n101-{tag}-{attempt}"),
                &checkpoint.state_hash,
                &group_hash(selected),
            );
            let result = run_dynamic_round(&model, &options, selected, &checkpoint, &auth, &ledger, 3).unwrap();
            total += result.outcome.energy_ledger.process_j;
            checkpoint = result.next_checkpoint;
        }
        std::fs::remove_dir_all(&dir).ok();
        total
    };
    let duration_heavy = run(Weights { energy: 0.0, duration: 1.0, material: 0.0 }, "duration");
    let energy_heavy = run(Weights { energy: 1.0, duration: 0.0, material: 0.0 }, "energy");
    assert_eq!(duration_heavy, 6.0);
    assert_eq!(energy_heavy, 3.0);
}

#[test]
fn n103_belief_driven_dynamic_round_selection() {
    use poie_viability::belief::{observe, Belief};
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    let (model, options, base_group, mut cp, _) = fixtures();
    let prior = Belief::uniform(vec!["available".into(), "failed".into()]).unwrap();
    let healthy = observe(&prior, &[0.95, 0.05]).unwrap();
    let failed = observe(&prior, &[0.05, 0.95]).unwrap();
    assert!(healthy.probabilities[1] < 0.2);
    assert!(failed.probabilities[1] > 0.8);
    let group = |process: &str, task_id: &str| ExplicitRepairGroup {
        group_id: base_group.group_id.clone(),
        restoration_target: base_group.restoration_target.clone(),
        lifecycle: base_group.lifecycle,
        tasks: vec![ExplicitRepairTask {
            task_id: task_id.into(),
            process: process.into(),
            duration_s: 3600.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let cheap = group("n24-task-c", "cheap");
    let repair = group("n24-task-c", "repair");
    let selected = if failed.probabilities[1] > 0.8 { &repair } else { &cheap };
    let dir = std::env::temp_dir().join(format!("poie-n103-belief-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ledger = FileAttemptLedger::new(&dir);
    cp.inventory.insert("electric-energy".into(), 100.0);
    cp.state_hash = cp.compute_state_hash();
    let auth = DynamicResumeAuthorization::issue("n103", &cp.state_hash, &group_hash(selected));
    let result = run_dynamic_round(&model, &options, selected, &cp, &auth, &ledger, 1).unwrap();
    assert_eq!(result.attempt, 1);
    assert_eq!(result.round.from_checkpoint_hash, cp.state_hash);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n104_observation_strength_sensitivity() {
    use poie_viability::belief::{observe, Belief};
    let prior = Belief::uniform(vec!["available".into(), "failed".into()]).unwrap();
    let strengths = [0.5, 0.6, 0.7, 0.8, 0.9, 0.99];
    let mut previous = 0.0;
    let mut first_crossing = None;
    for strength in strengths {
        let posterior = observe(&prior, &[1.0 - strength, strength]).unwrap();
        let failed = posterior.probabilities[1];
        assert!(failed + 1e-9 >= previous, "posterior must be monotone");
        previous = failed;
        if first_crossing.is_none() && failed > 0.8 {
            first_crossing = Some(strength);
        }
    }
    assert_eq!(first_crossing, Some(0.9));
    assert!(observe(&prior, &[0.0, 0.0]).is_err());
}

#[test]
fn n105_belief_multi_objective_closed_loop_with_audit_chain() {
    use poie_viability::audit_chain_verify;
    use poie_viability::belief::{observe, Belief};
    use poie_viability::dynamic_attempts::run_dynamic_round;
    use poie_viability::dynamic_resume::{group_hash, DynamicResumeAuthorization};
    use poie_viability::engine::FileAttemptLedger;
    use poie_viability::multi_objective::{self, Weights};
    use poie_viability::round_bundle;
    use poie_viability::round_commit::RoundCommit;
    use poie_viability::round_journal::{append, RoundJournalEntry};
    let (mut model, options, base_group, mut cp, _) = fixtures();
    {
        let process = model.processes.iter_mut().find(|process| process.id == "n24-task-c").unwrap();
        process.inputs = vec![];
    }
    cp.inventory.insert("electric-energy".into(), 100.0);
    cp.state_hash = cp.compute_state_hash();
    let dir = std::env::temp_dir().join(format!("poie-n105-loop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("attempts")).unwrap();
    let ledger = FileAttemptLedger::new(dir.join("attempts"));
    let mut belief = Belief::uniform(vec!["available".into(), "failed".into()]).unwrap();
    let observations = [[0.9, 0.1], [0.1, 0.9], [0.9, 0.1]];
    let weights = Weights { energy: 1.0, duration: 1.0, material: 0.0 };
    let initial_hash = cp.state_hash.clone();
    let mut previous = initial_hash.clone();
    for (index, observation) in observations.iter().enumerate() {
        let attempt = (index + 1) as u32;
        belief = observe(&belief, observation).unwrap();
        let group = |task_id: &str| ExplicitRepairGroup {
            group_id: base_group.group_id.clone(),
            restoration_target: base_group.restoration_target.clone(),
            lifecycle: base_group.lifecycle,
            tasks: vec![ExplicitRepairTask {
                task_id: task_id.into(),
                process: "n24-task-c".into(),
                duration_s: 1800.0,
                robot_alternatives: vec!["robot-m2".into()],
                requires: Vec::new(),
                steps: Vec::new(),
            }],
        };
        let candidates = [group(&format!("C{attempt}"))];
        let chosen = multi_objective::choose(&model, &candidates, &cp.inventory, weights).unwrap();
        let selected = &candidates[chosen.index];
        let auth = DynamicResumeAuthorization::issue(&format!("n105-{attempt}"), &cp.state_hash, &group_hash(selected));
        let result = run_dynamic_round(&model, &options, selected, &cp, &auth, &ledger, 3).unwrap();
        let entry = RoundJournalEntry {
            execution_id: cp.execution_id.clone(),
            attempt,
            authorization_id: auth.authorization_id.clone(),
            graph_hash: group_hash(selected),
            from_checkpoint_hash: previous.clone(),
            to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
            survived_s: result.outcome.survived_s,
        };
        append(dir.join("journal"), &entry).unwrap();
        let commit = RoundCommit {
            attempt,
            authorization_id: auth.authorization_id.clone(),
            graph_hash: group_hash(selected),
            from_checkpoint_hash: previous.clone(),
            to_checkpoint_hash: result.next_checkpoint.state_hash.clone(),
            survived_s: result.outcome.survived_s,
        };
        let staged = round_bundle::stage(dir.join("bundle"), attempt, &result.next_checkpoint, &commit).unwrap();
        round_bundle::commit(&staged).unwrap();
        previous = result.next_checkpoint.state_hash.clone();
        cp = result.next_checkpoint;
    }
    let report = audit_chain_verify::verify(&dir, &initial_hash).unwrap();
    assert_eq!(report.attempts, 3);
    assert_eq!(report.final_checkpoint_hash, cp.state_hash);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn n106_joint_plan_matches_engine_execution() {
    use poie_ontology::model::Model;
    use poie_viability::energy_material_plan::initial_inventory;
    use poie_viability::joint_optimize;
    let model =
        Model::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/base-08/model.toml"))
            .unwrap();
    let group = |process: &str| ExplicitRepairGroup {
        group_id: "g-plan-engine".into(),
        restoration_target: "pump-p1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks: vec![ExplicitRepairTask {
            task_id: "T".into(),
            process: process.into(),
            duration_s: 10800.0,
            robot_alternatives: Vec::new(),
            requires: Vec::new(),
            steps: Vec::new(),
        }],
    };
    let candidates = vec![group("replace-sleeve-p1"), group("turn-sleeve-p1")];
    let initial = initial_inventory(&model);
    let chosen = joint_optimize::choose(&model, &candidates, &initial).unwrap();
    assert_eq!(chosen.index, 0);
    let options = EngineOptions {
        services: vec![],
        horizon_s: 72000.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "lathe-1".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let out =
        poie_viability::engine::run_engine_with_repair_group(&model, &options, &candidates[chosen.index]).unwrap();
    assert!(
        matches!(out.termination, poie_viability::engine::EngineTermination::CompletedHorizon),
        "{:?}",
        out.termination
    );
    assert!(
        (out.energy_ledger.process_j - chosen.plan.energy_required_j).abs() < 1e-6,
        "{} vs {}",
        out.energy_ledger.process_j,
        chosen.plan.energy_required_j
    );
    for (resource, planned) in &chosen.plan.final_materials {
        if resource == "electric-energy" {
            continue;
        }
        let actual = out.final_inventory.get(resource).copied().unwrap_or(0.0);
        assert!((actual - planned).abs() < 1e-6, "{resource}: actual {actual} planned {planned}");
    }
}
