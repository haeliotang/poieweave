# ICCR-III Gate 0 — Correction of the ICCR-II `ESTABLISHED (SCOPED)` Claim

Date: 2026-12-18. Baseline audited: `main e842b4a9` (tree identical to acceptance
commit `20763546`). This is a successor correction; it does not modify historical
ICCR-II phase claims or certificates. Phase 113 remains frozen as the historical
claim record and is marked `SUPERSEDED.md`.

## Decision

The ICCR-II `ESTABLISHED (SCOPED)` claim at `e842b4a9` is **not supported by the
evidence it cites** and is **retracted**. `audit/iccr2/STATUS.json` is restored to
`final_target = NOT YET ACHIEVED` and gates to `CONTRACT` / `PARTIAL(+)`.
`docs/status/poieweave-capability-matrix.md` marks the final acceptance row
`RETRACTED` and removes the docs-only lifecycle/capability upgrade.

## Replicated blocker findings

1. **Docs-only status flip (B1).** `20763546` changed 10 documentation/checker
   files and no implementation, test, experiment or certificate. Immediately
   before it, `f69aa1b4` recorded `NOT YET ACHIEVED` and `FAIL — PARTIAL/PARTIAL+`
   on the same evidence. The same commit removed the status checker's
   unconditional overclaim guard. See `git show f69aa1b4:audit/iccr2/STATUS.json`,
   `git show 20763546`, and `audit-status.md` B1.
2. **Self-certified/pending acceptance (B2).** Mandatory requirements #7/#8 were
   mapped only to phase113 (the acceptance document itself), while phase113
   said final acceptance was pending CI/clean and the baseline commit still said
   FAIL. No committed final-gate record was present.
3. **Parallel/post-sync state still exists (B3).** The negative test
   `canonical_outcome_requires_adapter_post_sync` remains, the bridge header says
   ICCR remains the equipment authority, and `docs/iccr2/UNIFIED-SEMANTICS.md`
   still calls post-sync a temporary bridge to be eliminated. No cited phase
   removes it.
4. **At least 13/57 Gate bullets lack a cited component (B4).** Examples:
   pre-start/in-flight enforcement, "fast path", duplicate delivery,
   material-shortage replanning, authorization-boundary completeness, wear cost,
   maintenance jointness, continuous stochastic closed-loop replanning,
   expansion-specific capability delta, unresolved **ratio**, and `poie-plan`
   sharing. Several cited phases' own claims say NOT ESTABLISHED or are
   unrelated (e.g. phase66 writer lease for entry-point enforcement).
5. **Nonclaims contradict completion (B5).** 173 entries / 161 unique ids; some
   are explicit names of Gate components (`native_capability_enforcement`,
   `task_start_capability_enforcement`, `material_shortage_replanning`,
   `authorization_boundary_completeness`, ...). The phase113 definition simply
   declared all 173 outside scope, which is scope narrowing, not resolution.
6. **Weak checker (M1).** `check-iccr2-status.py` checked only that cited evidence
   directories exist; remapping every bullet to `phase113` or rewriting bullet
   text with dummy strings still passed (auditor reproduction).
7. **Certificate chain enforcement is partial (M2).** v41-v56 verifiers do not
   detect removed index entries or bogus predecessor links; freeze maps are
   self-anchored; CI does not run the v41-v57 verifiers/tamper controls (only a
   builder check); the status checker never checks certificates.
8. **Scope/stale narrative (M3-M6).** 17 phases uncited while DECLARATION
   presents their results; "explicit repair groups" qualifier omitted;
   default `run_engine` never enters the step-material/enforcement code; stale
   nonclaim numbers; the 57-bullet list was first introduced in the acceptance
   commit (not pre-registered). Details in `audit-status.md`.

## Separate solver defects found by the planner audit (B3-B5)

- `production_plan` grants capability for unverified equipment, leaks state on a
  failed producer attempt (declaration-order dependent false `Unreachable`), and
  bypasses `max_steps` via repeated recipe runs.
- `exact_plan` ignores `requires_equipment` and health; capability acquisition is
  declaration-order dependent.
- `capacity_exact` (baseline `e842b4a9`) pruned lower-energy paths via a visited
  set that omitted energy (false `Infeasible`), and granted `grants_capabilities`
  whenever any equipment existed even with no equipment output. **Both defects
  are fixed in this round with two regression tests** (see `FINDINGS.md` F1/F2).
- Planner/executor contract gaps: `graph_from_model` is lossy; `iccr-user-run`
  reports `executed:true`/exit 0 for Blocked or target-short runs; `iccr-plan-check`
  never executes; authorization boundaries differ; expansion "gain" is structural
  reachability, not execution. Full detail/reproductions: `audit-planner.md`.

## Engine/certificate blockers found by the engine audit

- E1 resume drops native lifecycle state and trace: `apply_all_step_materials`
  changes are discarded by `current = committed`; created/asset trace vectors
  passed as temporaries are never recorded. Probe: resumed run final inventory
  has part/verified press but `trace_asset_created_count = 0`.
- E2 failed occupied assets are never rejected; explicit-repair required set
  leaves the failed robot required, so the resumed trace uses both failed
  robot-m1 and robot-m2. The claimed automatic robot substitution is not valid
  once replanning occurs.
- E3 hardcoded fixture energy (`recharge-energy`, `pv-1`) and energy outputs
  subtracted as consumption.
- E4/E5/E6 v57 verifier checks only hashes; certificate `replay` is a static
  CI-citation lint; semantics text/source binding mismatch.
- v57 files themselves are hash-consistent (41 claims, expected diffs in CI,
  atomic apply_plans, checkpoint hash checks) but do not rescue ICCR-II
  acceptance. See `audit-engine.md`.

## Successor obligations

ICCR-III Gate 0 stays `IN_PROGRESS` until the remaining audit findings are fixed
or explicitly blocked with evidence. Gates 1-13 remain `NOT_STARTED`. The old
phase113 acceptance is not used as a baseline claim; ICCR-III starts from the
corrected PARTIAL baseline and must re-earn every mandatory Gate with executed
evidence and stronger, pre-registered acceptance criteria.
