# ICCR-III Gate 0 — Independent Baseline Audit (Round 1)

Audited baseline: `e842b4a9`; audit began from a clean checkout and the baseline
status was verified (`main` CI `50159175789` success; prior detached clean run
was reported by the previous session, not re-run by this audit). During the
audit the lead applied the F1/F2 `capacity_exact` fixes as an explicit successor
change; the planner auditor pinned its findings to the committed baseline.

## Result

**Gate 0 is PARTIAL, not complete.** The independent audit did not clear the
ICCR-II baseline claim: the phase113 `ESTABLISHED (SCOPED)` claim was a
documentation-only status flip and is **retracted** (see
`CORRECTION-ICCR2.md`). Gates 1–13 of ICCR-III remain `NOT_STARTED`.

Three independent audit lanes were assigned:

- **Status/history** (`audit-status.md`): 5 BLOCKER, 6 MAJOR, 4 MINOR findings —
  docs-only flip (B1), self-certified pending acceptance (B2), post-sync bridge
  still present (B3), 13/57 bullet evidence gaps (B4), nonclaims contradicting
  completion (B5), weak checker (M1), incomplete certificate-chain enforcement
  (M2), cumulative nonclaim registry (M3), stale narrative/matrix (M4),
  explicit-group scope omission (M5), un-pre-registered bullet list (M6).
- **Planner/executor/expansion** (`audit-planner.md`): 9 BLOCKER, 4 MAJOR —
  lossy `graph_from_model` (B1), `executed:true` on blocked/shortfall runs
  (B2), unsound `production_plan` (B3), `exact_plan` ignores equipment/health
  (B4), `capacity_exact` energy/capability defects at baseline (B5, now fixed),
  structural-only expansion gain and unused proposal costs (B6), authorization
  divergence (B7), weaker temporal executor (B8), `poie-plan` double-spend (B9),
  plus vacuous bridge tests (M4).
- **Engine/certificate** (`audit-engine.md`): E1 resume drops native lifecycle
  state and trace (created/commissioned/repaired/scrapped/wear changes and
  created/asset trace discarded); E2 failed occupied assets are not rejected and
  robot substitution still requires the failed robot; E3 hardcoded fixture energy
  (`recharge-energy`, `pv-1`) and energy outputs treated as consumption; E4 v57
  verifier only checks hashes/static lint, not claims/semantics; E5 certificate
  `replay` is static CI-citation lint, not execution; E6 v57 semantics/source
  coverage mismatch; explicit-group planning inventory delta 0 and global
  wear/repair/scrap/commission effects; checkpoint lacks resupply/energy interval;
  ReplanAuthorization is a public constant hash, not a signature. Details in
  `audit-engine.md`; the audit did verify v57 hash consistency, 41 claims,
  atomic apply_plans, checkpoint hash checks and capability enforcement for
  providers.

## What was verified genuine

The ICCR-II body of work is substantial and much of it is real executed
evidence (native creation/commissioning on explicit groups, three-generation
lineage, exact small planners, invariant provers, reference executor and
mutants, scale experiments, certificate v1–v57 files). The failure is the final
re-classification and several overbroad bullets, not the absence of work. The
corrected baseline is therefore **PARTIAL**, not zero.

## Round 1 deliverables

- ICCR-III contract files: `PREREG.md`, `MODEL-SPEC.md`, `CLAIMS.md`,
  `NON-CLAIMS.md`, `ACCEPTANCE.json`, `STATUS.json`, `EXPERIMENT-PROTOCOL.md`.
- Retraction/correction records and restored ICCR-II status.
- Fixed F1/F2 solver defects with regression tests; certificate chain pinned
  manifest + completeness checker; ICCR-III status checker wired into CI/check-all.
- Full audit reports retained under this directory.

## Next round priorities (Gate 0 closure before Gate 1)

1. Address planner/executor divergence: align `graph_from_model` with canonical
   Model constraints, make `iccr-user-run` require CompletedHorizon AND target
   achievement, make `iccr-plan-check` not report executable success without
   execution; fix `production_plan`/`exact_plan` unsoundness with regressions.
2. Close or explicitly block remaining Gate 0 evidence gaps (F4/F5/F6/F9/F10).
3. Only then begin Gate 1 state-space implementation with pre-registered
   acceptance and independent exact cross-check.
