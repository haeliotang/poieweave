// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_ontology::model::{
    AssetDoc, AssetStatus, FlowDoc, LotDoc, LotQuality, Model, ModelDoc, ProcessDoc, ResourceDoc, Verification,
    MODEL_SCHEMA,
};
use poie_viability::engine::{
    load_checkpoint, register_trusted_choice_set_for_research, resume_engine_with_authorization,
    run_engine_with_repair_group_to_checkpoint, verify_checkpoint_file, EngineOptions, EngineTermination,
    ExplicitRepairGroup, ExplicitRepairTask, RepairCheckpoint, RepairLifecycleMode, ReplanAuthorization,
    ReplanProposal,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

fn robot(id: &str) -> AssetDoc {
    AssetDoc {
        id: id.into(),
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
    }
}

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
        ResourceDoc {
            id: "robot-m1".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        },
        ResourceDoc {
            id: "robot-m2".into(),
            unit: "item".into(),
            mass_per_unit: None,
            description: String::new(),
            quality: LotQuality::Accepted,
        },
    ];
    let assets = vec![
        AssetDoc {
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
        },
        robot("robot-m1"),
        robot("robot-m2"),
    ];
    let processes = (0..2)
        .map(|index| ProcessDoc {
            id: format!("p{index}"),
            description: String::new(),
            inputs: vec![FlowDoc { resource: "ore".into(), quantity: "1 item".into() }],
            outputs: vec![FlowDoc { resource: "marker".into(), quantity: "1 item".into() }],
            occupies: vec!["machine-1".into(), "robot-m1".into()],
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
        })
        .collect();
    Model::from_doc(ModelDoc {
        schema: MODEL_SCHEMA.into(),
        name: "kill-child".into(),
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

fn group() -> ExplicitRepairGroup {
    let tasks = (0..2)
        .map(|index| ExplicitRepairTask {
            task_id: format!("t{index}"),
            process: format!("p{index}"),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m1".into()],
            requires: if index == 0 { vec![] } else { vec![format!("t{}", index - 1)] },
            steps: vec![],
        })
        .collect();
    ExplicitRepairGroup {
        group_id: "kill-child".into(),
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    }
}

fn options() -> EngineOptions<'static> {
    EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![poie_viability::survival::FailureEvent { at_s: 5.0, asset: "robot-m1".into() }],
        resupplies: vec![],
        resources: vec!["robot-m1".into(), "robot-m2".into()],
        alternative_pool: vec!["robot-m1".into(), "robot-m2".into()],
        battery: None,
        load_kw: 0.0,
    }
}

fn refresh_choice_set_certificate(cp: &poie_viability::engine::RepairCheckpoint, proposal: &mut ReplanProposal) {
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
    let mut hasher = Sha256::new();
    hasher.update(b"poie.choice-set-certificate/v1\x1f");
    hasher.update(payload.as_bytes());
    let certificate_hash = format!("{:x}", hasher.finalize());
    proposal.choice_set_certificate_hash = certificate_hash.clone();
    proposal.choice_set_certificate_payload = payload;
    register_trusted_choice_set_for_research(&certificate_hash);
}

fn prepare_resume(
    checkpoint: &RepairCheckpoint,
    suffix: &str,
) -> (ReplanProposal, ReplanAuthorization, ExplicitRepairGroup) {
    let mut proposal = ReplanProposal {
        proposal_id: format!("kill-resume-proposal-{suffix}"),
        execution_id: checkpoint.execution_id.clone(),
        checkpoint_hash: checkpoint.compute_state_hash(),
        group_id: checkpoint.group_id.clone(),
        unfinished_task_ids: checkpoint.unfinished_tasks.clone(),
        task_robots: BTreeMap::new(),
        proposal_constraints: vec!["one-shot".into()],
        choice_set_certificate_hash: "cert".into(),
        selected_candidate_hash: "cand".into(),
        choice_set_candidates: vec!["cand".into()],
        selected_candidate_resources: BTreeMap::new(),
        planned_start_s: 0.0,
        choice_set_certificate_payload: String::new(),
        protected_resume: false,
    };
    for task in &checkpoint.unfinished_tasks {
        proposal.task_robots.insert(task.clone(), vec!["robot-m2".into()]);
    }
    proposal.selected_candidate_resources = proposal.task_robots.clone();
    refresh_choice_set_certificate(checkpoint, &mut proposal);
    let authorization =
        ReplanAuthorization::issue(&format!("kill-resume-auth-{suffix}"), checkpoint, &proposal, "ONE_SHOT_REPLAN");
    let tasks: Vec<ExplicitRepairTask> = checkpoint
        .unfinished_tasks
        .iter()
        .map(|task| ExplicitRepairTask {
            task_id: task.clone(),
            process: format!("p{}", task[1..].parse::<usize>().expect("task index")),
            duration_s: 10.0,
            robot_alternatives: vec!["robot-m2".into()],
            requires: vec![],
            steps: vec![],
        })
        .collect();
    let resume_group = ExplicitRepairGroup {
        group_id: group().group_id,
        restoration_target: "robot-m1".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    (proposal, authorization, resume_group)
}

#[test]
fn killed_process_checkpoint_resumes_to_completion() {
    let path = std::env::temp_dir().join(format!("iccr2-kill-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-checkpoint-child"))
        .arg(&path)
        .spawn()
        .expect("spawn child");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !path.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(path.exists(), "checkpoint was not written");
    child.kill().expect("kill child");
    let status = child.wait().expect("wait");
    assert!(!status.success(), "child was expected to be killed");
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("json");
    let state_hash = value["checkpoint"]["state_hash"].as_str().expect("state hash").to_string();
    let trusted: BTreeSet<String> = BTreeSet::from([state_hash]);
    verify_checkpoint_file(&path, &trusted).expect("durable checkpoint verifies");
    let checkpoint = load_checkpoint(&path, "kill-child", &trusted).expect("load after kill");
    assert_eq!(checkpoint.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    assert_eq!(checkpoint.completed_tasks.len() + checkpoint.unfinished_tasks.len(), 2);

    let (proposal, authorization, resume_group) = prepare_resume(&checkpoint, "killed");
    let resumed =
        resume_engine_with_authorization(&model(), &options(), &resume_group, &checkpoint, &authorization, &proposal)
            .expect("resume after kill");
    assert!(matches!(resumed.termination, EngineTermination::CompletedHorizon), "{:?}", resumed.termination);

    // Differential control: a checkpoint produced without any process kill must
    // be bit-identical and resume to identical outcome fields.
    let (_, control_checkpoint) =
        run_engine_with_repair_group_to_checkpoint(&model(), &options(), &group(), "kill-child")
            .expect("control checkpoint");
    let control_checkpoint = control_checkpoint.expect("control checkpoint");
    assert_eq!(control_checkpoint.compute_state_hash(), checkpoint.compute_state_hash());
    let (control_proposal, control_authorization, control_group) = prepare_resume(&control_checkpoint, "control");
    let control = resume_engine_with_authorization(
        &model(),
        &options(),
        &control_group,
        &control_checkpoint,
        &control_authorization,
        &control_proposal,
    )
    .expect("control resume");
    assert_eq!(format!("{:?}", resumed), format!("{:?}", control));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn concurrent_process_crashes_recover_independently() {
    let dir = std::env::temp_dir();
    let path_a = dir.join(format!("iccr2-concurrent-a-{}.json", std::process::id()));
    let path_b = dir.join(format!("iccr2-concurrent-b-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path_a);
    let _ = std::fs::remove_file(&path_b);
    let mut child_a = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-checkpoint-child"))
        .args([path_a.to_str().unwrap(), "concurrent-a", "robot-m1"])
        .spawn()
        .expect("spawn a");
    let mut child_b = std::process::Command::new(env!("CARGO_BIN_EXE_iccr-checkpoint-child"))
        .args([path_b.to_str().unwrap(), "concurrent-b", "robot-m1"])
        .spawn()
        .expect("spawn b");
    let deadline = Instant::now() + Duration::from_secs(30);
    while (!path_a.exists() || !path_b.exists()) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(path_a.exists() && path_b.exists(), "both checkpoints must be written");
    child_a.kill().expect("kill a");
    child_b.kill().expect("kill b");
    child_a.wait().expect("wait a");
    child_b.wait().expect("wait b");

    let load = |path: &std::path::Path, execution: &str| {
        let value: serde_json::Value = serde_json::from_slice(&std::fs::read(path).expect("read")).expect("json");
        let state_hash = value["checkpoint"]["state_hash"].as_str().expect("state hash").to_string();
        let trusted: BTreeSet<String> = BTreeSet::from([state_hash]);
        load_checkpoint(path, execution, &trusted).expect("load")
    };
    let a = load(&path_a, "concurrent-a");
    let b = load(&path_b, "concurrent-b");
    assert_eq!(a.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    assert_eq!(b.asset_statuses.get("robot-m1"), Some(&AssetStatus::Failed));
    assert_ne!(a.compute_state_hash(), b.compute_state_hash());
    // Cross-execution loading is rejected.
    let value_a: serde_json::Value = serde_json::from_slice(&std::fs::read(&path_a).expect("read")).expect("json");
    let hash_a = value_a["checkpoint"]["state_hash"].as_str().expect("hash").to_string();
    assert!(load_checkpoint(&path_a, "concurrent-b", &BTreeSet::from([hash_a])).is_err());
    let _ = std::fs::remove_file(&path_a);
    let _ = std::fs::remove_file(&path_b);
}
