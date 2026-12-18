# ICCR-III Gate 0 — Findings Register (Round 1)

Baseline audited: `e842b4a9`. Evidence: `audit-status.md`, `audit-planner.md`
(and `audit-engine.md` when the engine audit completes). Every defect below was
found against the committed baseline unless marked otherwise.

| ID | Severity | Status | Finding | Evidence / action |
| --- | --- | --- | --- | --- |
| F1 | HIGH | **FIXED** | `capacity_exact` visited key omitted energy: a higher-energy prefix pruned a lower-energy path to the same state, yielding order-dependent false `Infeasible` under an energy budget. | Baseline `capacity_exact.rs`; fix replaces `visited` with `best_energy` dominance and skips stale pops. Regression tests: `lower_energy_path_to_same_state_is_not_pruned`. |
| F2 | HIGH | **FIXED** | `capacity_exact` granted `grants_capabilities` whenever any equipment existed, even when the firing had no equipment output (free capability). | Fix requires positive `equipment_output`; regression test `capability_grant_requires_equipment_output`. |
| F3 | CRITICAL | **CORRECTED** | ICCR-II phase113 `ESTABLISHED (SCOPED)` was a docs-only status flip on unchanged evidence; prior commit said NOT YET ACHIEVED; 13/57 bullets lack cited components; nonclaims contradict completion. | Retracted (`CORRECTION-ICCR2.md`); `audit/iccr2/STATUS.json` restored to NOT YET ACHIEVED/PARTIAL; phase113 `SUPERSEDED.md`; matrix rows corrected; checker restored to reject completion. |
| F4 | HIGH | OPEN | Gate evidence gaps: pre-start/in-flight enforcement, fast path, duplicate delivery, material-shortage replanning, authorization completeness, wear/maintenance, stochastic closed-loop, expansion delta, unresolved ratio, poie-plan sharing. | `audit-status.md` B4/B5; Gate 0 remains PARTIAL. |
| F5 | HIGH | OPEN | Planner/executor state contract divergence: `graph_from_model` is lossy; `iccr-user-run` reports `executed:true` and exit 0 for Blocked/target-short runs; `iccr-plan-check` never executes; authorization/verification mismatch. | `audit-planner.md` B1/B2/B7. |
| F6 | HIGH | OPEN | `production_plan` unsound (unverified equipment grants capability; failed producer attempt leaks state; `max_steps` bypassed by repeated runs); `exact_plan` ignores `requires_equipment` and health, order-dependent; `temporal_replan` is a weaker parallel executor; `poie-plan` double-spends one stock across goals; expansion gain is structural reachability only, declared costs/failure modes unevaluated. | `audit-planner.md` B3/B4/B6/B8/B9, M2–M4. |
| F7 | MAJOR | **MITIGATED** | Certificate chain v41–v56 hash-only verifiers miss index deletions and bad predecessor links; freeze is self-anchored; CI lacked verifier/tamper runs. | Added `scripts/check-certificate-chain.py` + pinned `cert-chain-manifest.json` (17 versions × 41 claims, freeze membership, predecessor links, manifest digest); wired to CI/check-all. Historical per-version verifiers remain unchanged; chain pin is the new audit anchor. |
| F8 | MAJOR | OPEN | Nonclaim registry is cumulative: 173 entries / 161 unique ids; mixes open gaps, superseded claims and generalisations; phase113 declared all outside scope. | `audit-status.md` B5/M3; historical STATUS preserved; ICCR-III must maintain its own classified open/nonclaim list. |
| F9 | MAJOR | OPEN | Default `run_engine` path never enters the native step-material/enforcement code; native evidence is explicit-group scoped. | `audit-status.md` M5; must be addressed in ICCR-III Gate 1/2, not hidden by scope qualifier. |
| F10 | MAJOR | PARTIAL | Stale narrative/numbers/matrix rows and unverified expansion rows; some fixed (current main, matrix rows, nonclaim counts, test counts), historical phase113 frozen with supersession note. | `audit-status.md` M4; fix in progress. |

## Immediate correction applied this round

1. Retracted phase113 completion; restored ICCR-II `STATUS.json` to NOT YET
   ACHIEVED and CONTRACT/PARTIAL(+) gates; updated DECLARATION/FINAL-AUDIT/REPORT;
   added `audit/iccr2/phase113/SUPERSEDED.md`; restored `check-iccr2-status.py`
   to reject any COMPLETE gate / final target claim.
2. Fixed F1/F2 in `capacity_exact.rs` and added two regression tests (ICCR tests
   244 → 246).
3. Added certificate-chain completeness pin/checker and ICCR-III contract
   checker, wired into `check-all.sh` and `.github/workflows/ci.yml`.
4. Created ICCR-III pre-registration, model spec, claims, non-claims, acceptance,
   status and experiment protocol; Gates 1–13 remain NOT_STARTED.

| F11 | CRITICAL | OPEN | Resume drops native lifecycle state + trace; explicit-group plan inventory delta is 0 and lifecycle effects are global; checkpoint lacks resupply/energy interval; ReplanAuthorization uses a public constant hash, not a signature. | `audit-engine.md` E1/E6; resume probe `canonical_bridge.rs:1701` reproduced trace_asset_created_count=0 after resume. |
| F12 | HIGH | OPEN | Failed occupied assets are never rejected; robot substitution still requires the failed robot (`trace resources` contains failed robot-m1 and robot-m2); "automatic robot substitution" claim is false once replanning occurs. | `audit-engine.md` E2; `n21r_checkpoint.rs` probes. |
| F13 | HIGH | OPEN | Hardcoded fixture energy: process id `recharge-energy` and asset `pv-1` requirements; energy outputs treated as consumption. | `audit-engine.md` E3; `survival.rs:1021-1029,1061-1068`, `engine.rs:1644-1655,1725-1736`. |
| F14 | MAJOR | OPEN | Certificate verifier only checks hashes/static lint (not claims/semantics); `replay` is static CI-citation lint, not experiment execution; v57 semantics/source coverage mismatches; native observatory manifest not bound to scrap/v57. | `audit-engine.md` E4-E6. |
