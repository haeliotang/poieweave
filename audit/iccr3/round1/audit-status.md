# ICCR-III Gate 0 — ICCR-II Status / History Audit (Round 1)

- Auditor: `status-auditor` (task-2)
- Repository: `/Users/hao/Documents/poieweave`, `main` @ `e842b4a9` (tree identical to acceptance commit `20763546`)
- Subject: ICCR-II acceptance/status/narrative/history/certificate integrity
- Read-only audit: only this report file was written. No implementation, audit, or certificate file was modified.
- Date: 2026-12-18

## Verdict

**BLOCKED — ICCR-II `ESTABLISHED (SCOPED)` at `e842b4a9` is not supported by the evidence it cites.**

All nine gate statuses were flipped from `CONTRACT` / `PARTIAL+` / `PARTIAL` to
`COMPLETE (SCOPED)` by a **documentation-only commit** (`20763546`) on an unchanged
evidence base. The commit immediately before it (`f69aa1b4`) recorded the opposite
verdict for the same evidence: `final_target = NOT YET ACHIEVED`,
`all required gates complete FAIL — PARTIAL/PARTIAL+`.
At least 13 of the 57 mandatory Gate bullets have a required component that the
cited evidence phases do not establish — in several cases the cited phase itself
pre-registers that component as `NOT ESTABLISHED` and no later phase ever verifies
it. The eight "mandatory acceptance requirements" include two that are
self-referential (`phase113` certifies the acceptance) and one that phase113 itself
marks as **pending** (`PENDING FINAL CI/CLEAN GATE`).

The scoped evidence body is real and substantial (96 of 113 phases are cited, many
bullets are genuinely evidenced at a scoped level). The failure is the final
re-classification, not the existence of the phase work. It cannot be carried
forward as an established baseline without correction.

Severity counts: **5 BLOCKER, 6 MAJOR, 4 MINOR**.

| ID | Severity | Finding (short) |
| --- | --- | --- |
| B1 | BLOCKER | All gates flipped to COMPLETE (SCOPED) in a docs-only commit; evidence base unchanged; prior commit and pre-registered discipline said NOT complete; overclaim guard removed in the same commit |
| B2 | BLOCKER | Mandatory acceptance #7/#8 self-certified by phase113 while phase113 says CI/clean gate pending; baseline/commit claims contradict the prior audit at `f69aa1b4` |
| B3 | BLOCKER | Gate 0 bullet "no parallel production state or post-sync masking" is contradicted: adapter post-sync test still exists and docs call it a temporary bridge "to be eliminated by Gate 1/2" |
| B4 | BLOCKER | 13 of 57 Gate bullets lack a required component in their cited evidence; several are contradicted by their own `NOT ESTABLISHED` claims (pre-start/in-flight, fast path, material shortage, authorization completeness, wear, maintenance, continuous closed-loop replanning, …) |
| B5 | BLOCKER | 173-entry nonclaim registry still contains never-verified nonclaims that are direct components of completed Gate bullets (`native_capability_enforcement`, `task_start_capability_enforcement`, `material_shortage_replanning`, `authorization_boundary_completeness`, …); the acceptance definition simply declares them out of scope |
| M1 | MAJOR | `check-iccr2-status.py` has no semantic power: it only checks evidence directories exist; arbitrary evidence remap, redefined bullets and dummy requirements all pass (reproduced) |
| M2 | MAJOR | Certificate chain/freeze enforcement is incomplete: v41–v56 verifiers do not detect deleted entries or bad predecessor links (reproduced); freeze hashes are self-anchored; CI does not run v41–v57 verifiers/tamper controls; status checker never touches certificates |
| M3 | MAJOR | Nonclaim registry is a cumulative, un-superseded log: 173 entries / 161 unique ids (10 repeated ids, 12 extra entries); includes 1 PARTIAL and 1 out-of-scope-tagged item; many entries are semantically superseded by later VERIFIED claims; docs present them as 173 open pre-registered nonclaims |
| M4 | MAJOR | Stale numbers and inconsistent narratives: FINAL-AUDIT says 171 nonclaims; phase113 report says 172; matrix says current main `da7e44d7`; matrix marks native lifecycle/capability enforcement VERIFIED by docs-only phase113; v1–v57 "FROZEN"; DECLARATION says acceptance at `f69aa1b4` vs ACCEPTANCE `a80d24b0`; 17 phases never cited though DECLARATION claims their results |
| M5 | MAJOR | Scope qualifiers omitted: native creation/enforcement is verified only for explicit repair groups (`VERIFIED (SCOPED, EXPLICIT GROUPS)`); default `run_engine` path never enters the step-material/enforcement code |
| M6 | MAJOR | 57 Gate bullet texts were never pre-registered: they exist only in ACCEPTANCE, committed together with the completion claim; no prior objective/bullet list is in the repo; cannot verify they were not tailored to existing evidence |
| m1 | MINOR | `docs/iccr2/GATE*.md` still say `Status: PARTIAL` and list unimplemented items |
| m2 | MINOR | `round: 117` and the promised "round report after merge" have no in-repo source/record |
| m3 | MINOR | `verify-canonical-claim-certificates-v57.py` prints `ok v18 certificates`; STATUS/DECLARATION freeze wording differs (`v1–v56` vs `v1–v40`) |
| m4 | MINOR | Duplicate nonclaim ids make "173 pre-registered non-claims" 12 entries larger than the 161 distinct nonclaims |

---

## BLOCKER findings

### B1 — Gate statuses were re-labelled, not re-evidenced

The only commit between the last "not complete" state and `main` is `20763546`
(`docs(iccr2): final scoped gate acceptance audit`), merged as `e842b4a9`. It changes
only documentation plus the status checker — **no engine/test/fixture/experiment/
certificate file is added or changed**:

```text
$ git show --name-only --format='' 20763546
audit/iccr2/DECLARATION.md
audit/iccr2/FINAL-AUDIT.md
audit/iccr2/REPORT.md
audit/iccr2/STATUS.json
audit/iccr2/phase113/ACCEPTANCE.json
audit/iccr2/phase113/CLAIMS.json
audit/iccr2/phase113/PREREG.md
audit/iccr2/phase113/REPORT.md
docs/status/poieweave-capability-matrix.md
scripts/check-iccr2-status.py
```

Immediately before that commit, on the *same evidence*, `f69aa1b4` had:

- `audit/iccr2/STATUS.json` (at `f69aa1b4`): `final_target: "NOT YET ACHIEVED"`;
  gates `gate0=CONTRACT`, `gate1–gate4,gate6=PARTIAL+`, `gate5,gate7,gate8=PARTIAL`.
  The diff in `STATUS.json` for `20763546` changes exactly those 9 strings plus
  `final_target` (and adds the phase113 nonclaim / phase count 112→113).
- `audit/iccr2/FINAL-AUDIT.md` (at `f69aa1b4`), lines 1–4:
  `# ICCR-II Final Audit (current, not final acceptance)` / `It does **not** mark the
  objective complete; required gates remain PARTIAL+.`; line 22:
  `all required gates complete    FAIL — PARTIAL/PARTIAL+`.
- `audit/iccr2/phase112/PREREG.md:13`: `Out of scope: changing gate statuses without new evidence.`
- `docs/iccr2/UNIFIED-SEMANTICS.md:54-55`: `Until native creation/enforcement land,
  Gate 1/2 remain NOT ESTABLISHED and no PARTIAL gate may be declared complete.`

The prior status checker enforced the discipline and rejected a completed gate
unconditionally; `20763546` deletes that guard and replaces it with a test that only
requires all gate strings to start with `COMPLETE`:

```diff
# git show 20763546 -- scripts/check-iccr2-status.py
-for gate, status in statuses.items():
-    if status.startswith("COMPLETE"):
-        sys.exit(f"iccr2 status overclaim: {gate} is {status}")
-if STATUS.get("final_target") != "NOT YET ACHIEVED":
-    sys.exit("iccr2 status must not claim final target before gates complete")
+all_complete = all(status.startswith("COMPLETE") for status in statuses.values())
+if all_complete:
+    ...
```

`audit/iccr2/phase113/*` (the ACCEPTANCE matrix, its PREREG and REPORT) were all added
in `20763546` as well, i.e. together with the verdict they justify. There is no
pre-registration of the 57-bullet matrix before the evidence existed (see M6).

**Reproduction**

```bash
git show f69aa1b4:audit/iccr2/STATUS.json | python3 -c \
  'import json,sys; d=json.load(sys.stdin); print(d["final_target"]); print(d["gates"])'
git show f69aa1b4:audit/iccr2/FINAL-AUDIT.md | sed -n '1,8p;20,30p'
git show --stat 20763546
git show 20763546 -- audit/iccr2/STATUS.json scripts/check-iccr2-status.py
```

### B2 — Mandatory acceptance #7/#8 are self-referential and pending

`phase113/ACCEPTANCE.json:600-611` maps the last two mandatory requirements only to
`phase113`:

- `all necessary gates meet explicit acceptance criteria` → `["phase113"]` (the
  acceptance audit certifies itself).
- `main CI green, detached clean check-all pass, working tree clean` → `["phase113"]`.

But `phase113/REPORT.md:22-23` says the opposite: *"Final acceptance is conditional on
this commit's main CI and detached clean check-all (recorded in the round report after
merge)."* And `phase113/CLAIMS.json:5` records the claim as
`VERIFIED (SCOPED, PENDING FINAL CI/CLEAN GATE)` — not verified. No round report or
machine-readable CI/check-all record exists in the repository:

```bash
git ls-files | grep -i round   # only crates/poie-viability/src/round_*.rs
grep -rn "detached clean check-all\|check-all pass\|CI green" audit/iccr2 docs/iccr3 2>/dev/null
# only acceptance text / phase113 report
```

The acceptance commit's DECLARATION says the criteria are met **at `f69aa1b4`**
(`audit/iccr2/DECLARATION.md:80-81`), while ACCEPTANCE says baseline
`a80d24b0` (`ACCEPTANCE.json:3`) and phase113 PREREG says baseline `f69aa1b4`
(`phase113/PREREG.md:3`). At `f69aa1b4` the gates were still `PARTIAL(+)` and that
commit's own FINAL-AUDIT recorded `FAIL`. Thus the claim "all nine required Gates
meet their mandatory bullet-level acceptance criteria at `f69aa1b4`" is directly
falsified by the repository's own audit at `f69aa1b4`.

### B3 — Gate 0 bullet "no parallel production state or post-sync masking" is contradicted by its evidence

`ACCEPTANCE.json:23-30` claims *"no parallel production state or post-sync masking"*
with evidence `[phase40, phase2, phase8]`.

What the cited/related evidence actually says:

- `audit/iccr2/phase1/REPORT.md:10-12`: "Added bridge tests reproducing the current
  split: `canonical_outcome_requires_adapter_post_sync` and the already-preserved
  scheduler capability-enforcement divergence."
- `docs/iccr2/UNIFIED-SEMANTICS.md:15-18`: the ICCR `Hypergraph` "must be a compiled
  input model, not a second live state. No ICCR runtime may hold production
  inventory/equipment state that is later 'synced' into canonical. **Adapter
  post-sync is an acknowledged temporary bridge to be eliminated by Gate 1/2**; it
  must never be presented as native integration."
- `docs/iccr2/UNIFIED-SEMANTICS.md:41-45`: "canonical outcome does not create ICCR
  equipment; the adapter must post-sync markers ... These tests are preserved as
  negative evidence **until Gate 1/2 replaces them**."
- The negative test still exists and still requires the post-sync:
  `crates/poie-iccr/tests/canonical_bridge.rs:429-439`; the `apply_outcome` helper
  (`canonical_bridge.rs:267-289`) is still used at lines 324 and 358. The file header
  still says: "ICCR remains the authority for equipment verification; the bridge
  transfers canonical inventory back into the ICCR runtime" (`canonical_bridge.rs:5-6`).
- `docs/iccr2/UNIFIED-SEMANTICS.md:3` remains `Status: DRAFT contract`.
- `phase40` only reproduces legacy-vs-native TOML difference; `phase2` adds native
  creation in the *explicit-group* path; `phase8` adds a planner→native path. None
  removes the ICCR adapter post-sync/parallel state, and no phase claim or report
  states that it is gone. `grep -rn "post.sync"` across `audit/iccr2` finds only
  phase1's negative-evidence text and the acceptance bullet.

If anything, the cited evidence establishes that the parallel state and post-sync
masking existed at least through phase1 and the negative test is preserved. The
elimination required by the bullet is not evidenced.

### B4 — Gate bullets with components not established by the cited evidence

Legend: bullet line = `audit/iccr2/phase113/ACCEPTANCE.json`; **Evidence gap** = why
the cited phases do not establish the requirement. Nonclaim ids named below are defined
in the cited phase's `CLAIMS.json` (mostly its `NOT ESTABLISHED` entries) and appear
verbatim in `STATUS.json:24-197`.

| # | Bullet (ACCEPTANCE line) | Required component not established | Why |
| --- | --- | --- | --- |
| 1 | Gate 2 — *pre-start and in-flight health/quality/capability/capacity/authorization checks* (`:94-103`) | pre-start, live in-flight | phase4 `PREREG.md:13-14` says `task-start enforcement NOT YET`, `capacity/health/quality/authorization enforcement NOT YET`; `REPORT.md:18-21` says "Task-start enforcement and cancellation/replanning ... not implemented". phase95 `REPORT.md:14-16`: "Automatic execution of these mid-run ... events inside the canonical engine remains NOT ESTABLISHED (this is a model-level audit)." phase88 `REPORT.md:12`, phase68 `REPORT.md:10-11`, phase75 `REPORT.md:11-12` likewise. Never verified later (`task_start_capability_enforcement`, `engine_live_midrun_quality_health_events`, `mid_run_quality_change_events`, sub-step/continuous enforcement all remain NOT ESTABLISHED). |
| 2 | Gate 2 — *all entry points (explicit groups, resume, fast path) enforce the same constraints* (`:134-140`) | "fast path" and consistency | `grep -rn "fast" audit/iccr2/phase*/REPORT.md audit/iccr2/phase*/PREREG.md` finds no fast path in ICCR-II. phase4 `PREREG.md:12` says only "all execution entry points share step enforcement (apply_all/apply_due covered)". The fourth cited phase, phase66, is `Concurrent Writer Exclusion` (`phase66/REPORT.md:1-12`) — a two-site writer lease race, unrelated to step-constraint entry points. |
| 3 | Gate 1 — *checkpoint/resume, duplicate delivery and crash never duplicate creation* (`:71-79`) | duplicate delivery | `grep -rn "duplicate delivery" audit/iccr2` returns exactly one hit: the acceptance bullet itself (`ACCEPTANCE.json:71`). No cited phase (22/33/47/48/49/90) mentions delivery/re-delivery semantics. Phase22 has one-scenario resume dedup (`no_duplicate_creation_across_resume VERIFIED (SCOPED, 1 SCENARIO)`), not delivery. |
| 4 | Gate 3 — *autonomous replanning after failure, material shortage or production failure* (`:190-198`) | material-shortage replanning | phase11 `PREREG.md:15-16`: "Out of scope: ... material-shortage replanning." phase11 `CLAIMS.json:8`: `material_shortage_replanning: NOT ESTABLISHED`. No later phase mentions material-shortage replanning (`grep -rni "shortage"` finds only price/market shortage in phases 83/102). |
| 5 | Gate 3 — *all plans remain within human-preset authorization boundaries* (`:211-217`) | completeness of boundary | phase31 `CLAIMS.json:6`: `authorization_boundary_completeness: NOT ESTABLISHED`. phase31 `REPORT.md:9-10` only tests two in/out cases (missing capability, missing equipment kind), not "all plans". |
| 6 | Gate 4 — *new equipment failure, wear and long-term maintenance cost* (`:240-246`) | wear | None of the cited phases 29/35/54/78 mentions wear (`grep -ni wear` → 0 hits in those reports/preregs). Wear evidence is in phases 5/7/68/75 which are not cited for this bullet. |
| 7 | Gate 3 — *joint production, maintenance, inventory, energy and equipment capacity* (`:163-169`) | maintenance (and jointness) | None of the cited phases 15/30/31/103 mentions maintenance/repair/wear (`grep -rni "maintenance\|repair\|wear"` → 0 hits). phase31 is authorization-bounded planning, not joint production planning. |
| 8 | Gate 6 — *closed-loop replanning under continuous random failures and scarcity* (`:389-394`) | continuous random failures + replanning | phase19 `REPORT.md:5-12` is one seeded fault in cycle 0 over four cycles; phase41 `REPORT.md:5-12` replays two seeded faults but does not replan (only termination/deterministic replay); phase28 `REPORT.md:12-13` explicitly accepts `Blocked` outcomes and says "No held-out suite or continuous stochastic replay is claimed." `stochastic_failure_scarcity_replanning` (phase18 `CLAIMS.json:7`) and `continuous_stochastic_replay` (phase28 `CLAIMS.json:7`) remain NOT ESTABLISHED. |
| 9 | Gate 7 — *failure, repair and recovery; pre/post-expansion net capability change* (`:423-428`) | expansion-specific net capability change | phase109 `CLAIMS.json:7`: `repair_state_and_expansion_delta_snapshot_fields: NOT ESTABLISHED`. phase110 `REPORT.md:11-13` adds a generic before/after `capability_delta` and says "a full expansion decision audit remain[s] NOT ESTABLISHED". No cited phase computes a pre/post-expansion capability delta. |
| 10 | Gate 8 — *runtime, memory, search states, optimality gap and unresolved ratio recorded* (`:495-503`) | unresolved "ratio" | phase58 `REPORT.md:7-9` records "an explicit `unresolved` **flag** for SearchLimit" and `phase72/REPORT.md:7-8` says SearchLimit is reported "as unresolved rather than gap 0". No ratio is computed; `grep -rni "unresolved.ratio"` in `audit/iccr2` finds only phase58's title. |
| 11 | Mandatory acceptance #2 — *poie-plan, poie-expansion and ICCR share the unified industrial semantics* (`:547-551`) | poie-plan sharing | No `audit/iccr2` report/prereg mentions `poie-plan` at all (`grep -rn "poie-plan\|poie_plan"` → 0). phase23 covers ICCR→Model→`poie-expansion` only; phase50 covers an ICCR user-model planner. The only poie-plan bridge test, `crates/poie-iccr/tests/canonical_bridge.rs:397-425`, is a weak smoke test from ICCR phase17 (not cited; only calls `plan(&request).expect(...)` with a `Restore` goal and accepts an empty plan). |
| 12 | Gate 5 — *closed-loop validation with wear, loss and disturbances* (`:313-318`) | closed-loop validation | phase24 `REPORT.md:7-13` computes a robust region that is **empty** under failure/material loss (negative result), phase41 is replay determinism only, phase44 is a scope classification. No cited phase runs a closed-loop policy under combined wear+loss+disturbances. (partial/arguable) |
| 13 | Gate 2 — *capability change triggers dependency analysis, cancellation or dynamic replanning* (`:124-131`) | in-engine trigger; dependency analysis/cancellation | The cited replanning is offline loop/planning-model only: phase11 is a planner from explicit state (phase4 `REPORT.md:20` says cancellation/replanning not implemented), phase95 is a model-level audit (engine-live NOT ESTABLISHED), phase97 `REPORT.md:13-15` says "Full integration ... into the canonical engine ... remains NOT ESTABLISHED". Only phase19's per-cycle loop replans after a seeded fault. (partial/arguable due to "or") |

Additional evidence mapping observations (not counted in the 13):

- Gate 1 bullet 1 (`:39-51`) requires "cost"; none of the cited phases 2/3/13/100/108
  reports the word cost/consumption (phase2 only says process inputs/outputs remain
  the material/energy path). "cost" is never explicitly recorded/verified for a new
  device.
- Gate 8 bullet 6 (`:515-523`) cites phase54 and 63 where "No engine change" and the
  cert head is unchanged, so they do not themselves show "successor certificates
  issued per semantic change" (phases 94/108 do).
- `phase113` REPORT says "all nine Gates satisfy their bullet-level acceptance
  criteria", but the matrix cites only 96 of 113 phases; 17 phases
  (`phase53,56,57,68,71,75,76,83,86,87,92,101,102,104,105,106,107`) are never cited
  anywhere in ACCEPTANCE even though the DECLARATION's "what is established" lists
  results from several of them (two-market equilibrium 83/102, quorum 104–107,
  allocator attribution 87, scrap recycling 92, atomic-wear 76, …). The matrix is
  therefore not an index of the acceptance evidence the narrative relies on.

### B5 — The 173-entry nonclaim registry contradicts scoped Gate completion

`ACCEPTANCE.json:6` states: *"Generalizations listed in STATUS.nonclaims are outside
the scoped acceptance criteria and remain NOT ESTABLISHED."* But `STATUS.json:24-197`
includes entries that are not "generalisations outside the gates" but explicit
components of the mandatory bullets:

- `native_capability_enforcement` — `NOT ESTABLISHED` in phases 1, 2, 3 and 4
  (`phase1/CLAIMS.json:8`, `phase2/CLAIMS.json:9`, `phase3/CLAIMS.json:29`,
  `phase4/CLAIMS.json:9`), never VERIFIED in any phase. This is the literal name of
  `gate2_native_capability_enforcement` and of mandatory acceptance #1 ("native
  creation and capability enforcement in canonical production path").
- `task_start_capability_enforcement`, `capacity_health_quality_authorization_enforcement`
  (`phase4/CLAIMS.json:7-8`), `engine_live_midrun_quality_health_events`
  (`phase95/CLAIMS.json:6`), `mid_run_quality_change_events`
  (`phase88/CLAIMS.json:6`), `sub_step_continuous_health_sampling`
  (`phase68/CLAIMS.json:6`), `canonical_in_engine_continuous_health_enforcement`
  (`phase75/CLAIMS.json:6`) — all inside Gate 2 bullet 1.
- `capability_loss_cancellation_replanning` (`phase4/CLAIMS.json:9`),
  `autonomous_mid_run_replanning` and `material_shortage_replanning`
  (`phase11/CLAIMS.json:7-8`) — inside Gate 2 bullet 4 / Gate 3 bullet 6.
- `authorization_boundary_completeness` (`phase31/CLAIMS.json:6`) — inside Gate 3
  bullet 8.
- `explicit_revocation_event` (`phase52/CLAIMS.json:7`), `mid_step_revocation`
  (`phase26/CLAIMS.json:8`) — inside Gate 2 bullet 2 ("revocation").
- `stochastic_failure_scarcity_replanning` (`phase18/CLAIMS.json:7`),
  `continuous_stochastic_replay` (`phase28/CLAIMS.json:7`) — inside Gate 6 bullet 7.
- `occupancy_release_cross_check` (`phase21/CLAIMS.json:6`),
  `occupancy_release_event_cross_check` (`phase15/CLAIMS.json:7`),
  `parallel_occupancy_cross_check` (`phase27/CLAIMS.json:7`),
  `full_trace_energy_cross_implementation` (`phase10/CLAIMS.json:7`) — inside Gate 7
  bullets 1–2.
- `repair_state_and_expansion_delta_snapshot_fields` (`phase109/CLAIMS.json:7`),
  `cross_binary_differential_and_full_expansion_decision_audit`
  (`phase110/CLAIMS.json:6`) — inside Gate 7 bullet 3.

None of those ids is ever `VERIFIED` in any of the 113 phase `CLAIMS.json` files
(verified programmatically: 154 of 161 unique nonclaim ids never get a later VERIFIED
claim with the same id). The acceptance cannot simultaneously say "the component
remains NOT ESTABLISHED" and "the bullet that requires it is COMPLETE (SCOPED)"
unless it explicitly narrows the bullet — and it does not.

The root cause is structural: `scripts/check-iccr2-status.py:52-59` derives
`status.nonclaims` as *every claim whose status does not start with `VERIFIED` across
all phases*. There is no separate open-versus-resolved classification. Any early
"NOT YET" statement is frozen into the authoritative nonclaim list forever, including
ones later superseded. So the same list is treated as (a) 173 live residual gaps to
justify scoping and (b) harmless history — which is internally inconsistent.

---

## MAJOR findings

### M1 — `check-iccr2-status.py` is a directory-existence checker, not an acceptance checker

`scripts/check-iccr2-status.py:20-43` in the "all gates complete" branch only checks
that `audit/iccr2/<evidence>` is a directory. It does not read the cited phase's
REPORT/CLAIMS, does not match claim ids or test names, does not verify the evidence
supports the bullet, and does not compare the bullet/requirement text to any canonical
list. The remaining checks are string containment on the narrative docs
(`:73-89`) and sorted equality of nonclaim ids (`:52-59`).

Reproduced in an isolated copy (`/tmp/iccr-status-test`, only `STATUS.json` +
`phase*/CLAIMS.json` + narrative + ACCEPTANCE + checker):

1. Baseline copy → `ok iccr2 status: 113 phases, 173 nonclaims, gates COMPLETE (SCOPED)`.
2. Replace **all 57 bullets' `evidence` arrays and all 8 mandatory evidence arrays with
   only `["phase113"]`** (phase113 contains no executed test — it is the docs-only
   acceptance commit) → still `ok ... gates COMPLETE (SCOPED)`, exit 0.
3. Replace all 57 bullet requirement texts with `"redefined dummy bullet"` and all 8
   mandatory requirements with `"dummy 0".."dummy 7"` → still passes, exit 0.

So the checker cannot detect scope narrowing, bullet redefinition, bogus evidence
citations, or a bullet requiring a nonclaim. It also never reads `docs/research`,
certificate indexes or freeze files (see M2). Before `20763546` the same script had an
unconditional overclaim guard; that guard was removed by the same commit that relied
on it being gone (`git show 20763546 -- scripts/check-iccr2-status.py`).

### M2 — Certificate chain/freeze integrity is only partially enforced

Present state: `verify-canonical-claim-certificates-v41.py` … `-v57.py` all exit 0 at
`e842b4a9`, and each index (`v41`…`v57`) has 41 entries (local run of all 17 verifiers).

- `scripts/verify-canonical-claim-certificates-v41.py:7-10` (identical pattern for
  v42–v56): loads index vN and freeze `audit/iccr2/phase*/historical/vN-certificate-hashes.json`,
  then checks `sha256(cert file) == H[entry]` **only for entries present in the current
  index**. No expected count, no predecessor check, no index-membership check against
  the previous version.
- **Deletion is not detected.** In `/tmp/iccr-freeze-test`, dropping the first entry
  from both `canonical-claim-certificate-index-v41.json` and the freeze hash map makes
  `verify-...-v41.py` print `ok v41 historical certificates frozen: 40` and exit 0;
  dropping another entry from the index only prints `39` and exits 0. A claim can be
  removed from the "frozen" chain without any verifier complaining.
- **Predecessor links are not checked for v41–v56.** A rewritten v41 certificate with
  `predecessor.path = "experiments/DOES-NOT-EXIST/certificate.json"` and a matching
  new hash in the freeze hash map passes `verify-...-v41.py` exit 0. Only the v57
  verifier checks its own predecessor (`scripts/verify-canonical-claim-certificates-v57.py:27-29`,
  against the current v56 index entry + file hash). The v41–v56 "predecessor links"
  check claimed in `FINAL-AUDIT.md:12` (`PASS (v57 verifier/tamper)`) is therefore not
  a chain check for those versions.
- **Freeze is self-anchored in the same working tree:** the freeze JSON hash map is an
  ordinary repo file with no digest/pin checked by any script; rewriting a certificate
  *and* its freeze entry passes (demonstrated above).
- **CI does not run the v41–v57 verifiers or tamper controls.** `.github/workflows/ci.yml`
  has 0 matches for `verify-canonical-claim-certificates-v41..v57.py` and 0 for
  `check-canonical-claim-certificate-tamper-v41..v57.py`; its only touches are
  `scripts/check-iccr2-status.py` (line 56) and the v57 *builder* check
  `python3 scripts/build-canonical-claim-certificates-v57.py --check` (e.g. line 1056,
  repeated in 9 places). Those do not verify v41–v56 hashes/tamper. All v41–v57
  verifier + tamper steps and `build-...-v57.py --check` are in local
  `scripts/check-all.sh:56-72` (and 25, 73+). So "main CI green" does not establish
  the v41–v57 freeze; only the detached `check-all` could, and no record of that run
  is committed (B2).
- `scripts/check-iccr2-status.py` contains no reference to `docs/research` or
  `historical`; its certificate-head check is merely `if "v57" not in <doc>`
  (`:69-75`). Changing `certificate_head` to any string and writing that string into
  the three docs would pass the status checker regardless of the actual chain.
- Minor: the v57 verifier prints `ok v18 certificates` (`...v57.py:31`). There is no
  v57 freeze hash file by design (v57 is the current head); the capability matrix's
  "v1–v57 certificate chain | FROZEN / VERIFIED" (`docs/status/...:189`) is
  inaccurate for the current head.

The freeze files under `audit/iccr2/phase*/historical/` themselves are real
(`v41`–`v56`, 41 entries each; `v40` in `phase2/historical`; earlier versions
elsewhere). The verifiers do detect modification of a listed certificate, and
`build-canonical-claim-certificates-v57.py --check` recomputes all v57 certs. But as a
chain/freeze guarantee this is partial: no completeness, no predecessor chain for
v41–v56, no external anchor, not in CI, not in the acceptance checker.

### M3 — The nonclaim registry is a cumulative log, not a current gap list

`STATUS.json:24-197` has 173 entries but only **161 distinct ids**: 10 ids are repeated
(12 extra occurrences): `allocator_level_memory_attribution`×2,
`capacity_quality_authorization_enforcement`×2, `full_temporal_expansion_integration`×2,
`general_scheduler_nondeterminism`×2, `general_vector_addition_systems`×2,
`independent_prover_implementation`×2, `long_run_expansion_classes`×2,
`memory_profile_at_scale`×3, `mutation_adequacy_threshold`×2,
`native_capability_enforcement`×3. Composition by status: 171 `NOT ESTABLISHED`,
1 `NOT ESTABLISHED (OUTSIDE SCOPED GATES)`, 1 `PARTIAL (capability admission, phase4)`
(`phase3` scheduler visibility; later phase4 verifies `newly_commissioned_asset_used_by_later_task`).
So "173 pre-registered non-claims" counts duplicate pre-registrations, one PARTIAL, and
one item explicitly tagged as outside the gate set (it is still in the same list).

At the **semantic** level many entries are superseded by later VERIFIED claims under
different ids: e.g. `native_asset_creation` (phase1) vs phase2
`canonical_native_creation_transaction`; `commissioning_lifecycle` (phase2) vs phase3
`commissioning_unknown_to_available`; `checkpoint_resume_creation_dedup` vs phase22
`no_duplicate_creation_across_resume`; `scheduler_visibility_of_new_assets` vs phase4
`newly_commissioned_asset_used_by_later_task`; `three_generation_lineage` (phase8) vs
phase9 `three_generation_native_reproduction` + `asset_lineage_recording`;
`long_run_expansion_classes` (9,14) vs phase18's three `long_run_*_class` claims;
`lineage_checkpoint_persistence` vs phase13 `asset_lineage_trace_persistence`;
`three_generation_failure_recovery` vs phase14 `three_generation_recovery_from_failure`;
`quality_enforcement` (30) vs phase39/88 quality gate claims;
`external_identity_issuer_tokens` vs phase53/64; `mid_step_revocation` vs phase52;
`opportunity_cost_valuation` (29) vs phase54 (id-level superseded); `creation_heavy_native_scale`
(17) vs phase38 (id-level); `construction_period_service_loss` (23) vs phase29;
`user_network_end_to_end_execution` (50) vs phase51; `continuous_stochastic_failure_replay`
(19) vs phase41 (id-level); `random_graph_mutant_campaign` (62) vs phase69 (id-level).
Only 7 ids are superseded under the *same* id, but at least ~20 more are answered by
differently-named later claims. This is why the "173 nonclaims" count cannot be read as
"173 remaining gaps": it mixes answered early-stage "NOT YET" items, live gaps, and
outside-scope generalisations.

`STATUS.json`'s nonclaim list is produced by the status checker, not maintained with a
supersession field; `DECLARATION.md:55` calls it "The authoritative list", and
`ACCEPTANCE.json:6` calls all of it "outside the scoped acceptance criteria". Those two
readings conflict with the superseded items.

### M4 — Stale numbers, inconsistent narrative, and unsupported matrix rows

Concrete inconsistencies (all current at `e842b4a9`):

| Claim | Location | Actual |
| --- | --- | --- |
| `non-claims enumerated (171)` | `audit/iccr2/FINAL-AUDIT.md:20` | 173 entries / 161 unique (`STATUS.json:24-197`). Stale since phase112 (its report already said 171 while phase112 added one). |
| `STATUS.json.nonclaims (172 entries)` | `audit/iccr2/phase113/REPORT.md:14` | 173 (the phase113 nonclaim is #173). |
| `current main: da7e44d7` | `docs/status/poieweave-capability-matrix.md:3` | `e842b4a9`; `da7e44d7` is PR #821 (far ancestor). |
| `ICCR-II native lifecycle/capability enforcement | VERIFIED (SCOPED) | audit/iccr2/phase113` | `docs/status/...:185` | phase113 is docs-only (`git show --stat 20763546`); it adds no test or artifact for lifecycle/capability enforcement. Changed from `NOT ESTABLISHED | pending` in `20763546`. |
| `v1–v57 certificate chain | FROZEN / VERIFIED` | `docs/status/...:189` | v57 is current issued head, not frozen; `STATUS.json:4` says "v1-v56 frozen"; `DECLARATION.md:4` says "v1–v40 frozen per objective". |
| acceptance `at f69aa1b4` | `DECLARATION.md:80-81` | `ACCEPTANCE.json:3`/`STATUS.json:2` say `a80d24b0`; `phase113/PREREG.md:3` says `f69aa1b4`; at `f69aa1b4` gates were PARTIAL. |
| Gate 8 bullet 7: *capability matrix, DECLARATION, REPORT and FINAL-AUDIT consistent* | `ACCEPTANCE.json:526-530` (evidence 112,113) | false by the above rows; plus `phase113/REPORT.md:14` vs `FINAL-AUDIT.md:20`; plus 17 phases never cited. |
| `all required gates complete PASS` | `FINAL-AUDIT.md:22` | contradicts the prior audit at `f69aa1b4` ("FAIL — PARTIAL/PARTIAL+"), the `DECLARATION` baseline, and B1–B5. |

Additionally the capability matrix's change replaces `NOT ESTABLISHED | pending` with
`VERIFIED (SCOPED)` on the very row "ICCR-II native lifecycle/capability enforcement",
citing `audit/iccr2/phase113`. That is an unsupported upgrade: phase113 only writes
documents. The matrix was not itself re-verified by phase112/113 despite the bullet.

Narrative/evidence coverage mismatch: ACCEPTANCE cites 96/113 phases; the 17 uncited
include 53 (external identity tokens), 56 (concurrent process crash), 57 (simultaneous
failures), 68 (health trace audit), 71 (stale lease), 75 (sub-step sampling), 76
(atomic wear), 83 (endogenous price feedback), 86 (quorum writer fence), 87 (allocator
attribution), 92 (scrap recycling), 101 (scrap export), 102 (two-market equilibrium),
104–107 (quorum certificate / TCP protocols). Yet `DECLARATION.md:28-50` and
`REPORT.md:52-56` present many of these as established results. So "all mandatory
bullet evidence" is mapped, but the narrative's "what is established" is not confined
to the matrix (and Gate 8's consistency bullet is not met).

### M5 — Scope qualifiers are omitted: "explicit groups" only; default `run_engine` path unaffected

- `audit/iccr2/phase2/CLAIMS.json:5`: `canonical_native_creation_transaction` is
  `VERIFIED (SCOPED, **EXPLICIT GROUPS**)`. The ACCEPTANCE Gate 1 bullets and mandatory
  acceptance #1 say "canonical production path" without this qualifier.
- In the engine, `step_material` is set `true` only by `start_explicit_repair`
  (`crates/poie-viability/src/engine.rs:1973`); the default running state has
  `step_material: false` (`engine.rs:1312`) and `apply_due_step_materials` returns
  early unless it is true (`engine.rs:1687`). `apply_all_step_materials` /
  `apply_due_step_materials` are the only callers of `enforce_step_capabilities`
  (`engine.rs:1627`, `1708`). `run_engine` calls `run_engine_inner` with
  `explicit_group = None` (`engine.rs:1982-1998`); the main loop only builds a
  `RunningRepair` with `step_material: true` comes from `start_explicit_repair`
  (`engine.rs:3110-3130`, `1973`). The only other path, `start_repair` (used when
  failures are pending but no explicit group is given), sets `step_material: false`
  (`engine.rs:1292-1312`). Therefore the standard `run_engine` path (no explicit repair
  group) does not apply native creation/commissioning/wear/enforcement; those apply
  only to explicit-repair-group execution (`run_engine_with_repair_group*`) and the
  user CLIs that derive explicit tasks (phase51/59/67). This is a real scope limitation
  not stated in the matrix.
- Also the "fast path" mentioned in Gate 2 bullet 5 is absent from ICCR-II entirely
  (`grep` no match), while the earlier `audit/phase92` calls a resume path "fast path";
  no ICCR-II phase tests that path.

### M6 — The mandatory Gate bullet list was never pre-registered before the evidence

The 57 bullet requirements exist only in `audit/iccr2/phase113/ACCEPTANCE.json` (one
unique phrase, `pre-start and in-flight`, returns only ACCEPTANCE; `single authoritative
versioned state`, `all plans remain within human-preset`, etc. likewise). The file was
added in `20763546`, the same commit as the completion claim. Earlier in the repo only
first-slice `docs/iccr2/GATE*.md` documents exist (all `Status: PARTIAL` with "Not
implemented" lists) and no committed objective/requirement list. There is no prior
artifact against which to check that the bullet text was not narrowed (e.g. "or" in
"failure, material shortage or production failure", "pre-start and in-flight",
"all plans", "no parallel production state"). Consequently the audit cannot establish
fidelity of the acceptance matrix to the original objective; it can only audit the
matrix against the evidence. This is a process/scientific-validity finding, and it is
the mechanism by which B3/B4/B5 become possible.

---

## MINOR findings

- **m1** — `docs/iccr2/GATE1-NATIVE-CREATION.md:3-5`, `GATE3-PRODUCTION-PLANNING.md:3-4`,
  `GATE4-NATIVE-EXPANSION.md:3-4`, `GATE6-THREE-GENERATION.md:3-4`,
  `GATE7-REFERENCE.md:3-4`, `GATE7-TRACE.md:3-4` all still say `Status: PARTIAL` and
  list items "NOT ESTABLISHED" (e.g. Gate 1 "checkpoint dedup... NOT ESTABLISHED").
  They are labelled "first slice" and appear untouched since December 11, but no
  document says they are superseded; a reader following the repo's own gate docs finds
  PARTIAL statuses that conflict with `STATUS.json`.
- **m2** — `ACCEPTANCE.json:4` `"round": 117` has no in-repo source, and
  `phase113/REPORT.md:23` promises a "round report after merge" that does not exist
  (`git ls-files | grep -i round` → only engine `round_*.rs` modules).
- **m3** — `scripts/verify-canonical-claim-certificates-v57.py:31` prints
  `ok v18 certificates` (copy/paste); `STATUS.json:4` "v1-v56 frozen; v41-v57 issued"
  vs `DECLARATION.md:4` "v1–v40 frozen per objective; v41–v57 issued" vs matrix:189
  "v1–v57 ... FROZEN / VERIFIED".
- **m4** — 173 nonclaim entries vs 161 distinct ids (see M3); duplicate count not
  disclosed anywhere.

---

## Answers to the seven requested checks

1. **Gate bullets whose cited evidence does not establish the claim** — Yes, at least
   13 of 57 (B4 table). Strongest: Gate 0 no-post-sync; Gate 2 pre-start/in-flight,
   fast path; Gate 3 material shortage, authorization completeness; Gate 4 wear;
   Gate 3 maintenance; Gate 6 continuous closed-loop replanning; Gate 7 expansion
   delta; Gate 8 unresolved ratio; mandatory #2 poie-plan. Some cited phases are
   plainly unrelated (phase66 writer lease for entry-point enforcement) or
   model-level only (phase95/97 for engine in-flight behavior).
2. **Historical PARTIAL/PARTIAL+ silently upgraded to COMPLETE (SCOPED) despite
   remaining nonclaims** — Yes. B1: all nine gates changed in a docs-only commit;
   `gate0 CONTRACT→COMPLETE`, `gate1–4,6 PARTIAL+→COMPLETE`, `gate5,7,8 PARTIAL→COMPLETE`.
   The previous commit's own audit said not complete; phase112 prereg forbade status
   changes without new evidence; UNIFIED-SEMANTICS forbade declaring PARTIAL gates
   complete. Nonclaims from the cited phases still name missing components (B5).
3. **Scope narrowing / redefining mandatory Gate bullets** — Yes, by construction:
   the 57-bullet list is first introduced in the acceptance commit (M6); the
   acceptance `definition` declares all 173 nonclaims "outside the scoped acceptance
   criteria" regardless of whether they are components of a bullet (B5); the
   explicit-groups qualifier is dropped from Gate 1/mandatory #1 (M5); "fast path" is
   asserted with no corresponding evidence (B4 #2). The checker cannot detect any
   narrowing (M1).
4. **Stale numbers / narrative inconsistencies** — Yes, at least the table in M4:
   171 vs 173 nonclaims; 172 vs 173; current main `da7e44d7`; baseline `f69aa1b4` vs
   `a80d24b0`; matrix row VERIFIED by docs-only phase113; v1–v57 "FROZEN"; gate
   design docs still PARTIAL; 17 uncited evidence phases.
5. **Evidence file existence/content mismatches** — All evidence directories exist
   (the checker's only real assertion). Content mismatches are the B3/B4 table:
   cited phase reports explicitly say the required property is NOT ESTABLISHED
   (phase4/88/95/68/75/31/11/109/110), or the cited phase is unrelated (phase66,
   phase31 for joint planning). No phase report was found missing/empty.
6. **Do the 173 nonclaims contradict scoped completion?** — Yes, in the following
   precise sense: 154 of 161 unique ids are never followed by a same-id VERIFIED
   claim, and a subset of those (B5 list) are explicit components of the mandatory
   bullets. Additionally many entries are semantically superseded by differently
   named later claims (M3), so the list cannot be treated as a clean "remaining gaps"
   list either. At minimum `native_capability_enforcement`,
   `task_start_capability_enforcement`, `material_shortage_replanning`,
   `authorization_boundary_completeness`, `canonical_engine_continuous_time_replanning`,
   `engine_live_midrun_quality_health_events`, `explicit_revocation_event`,
   `stochastic_failure_scarcity_replanning`, `continuous_stochastic_replay`,
   `repair_state_and_expansion_delta_snapshot_fields` directly contradict completed
   bullets/requirements.
7. **Are certificate chain v1–v57 freeze/integrity checks actually enforced?** —
   Partially. Existing verifiers pass for the current tree, and check-all runs them
   (including tamper). But: (a) v41–v56 verifiers are hash-only over current-index
   entries — deletion and bad predecessor links pass (reproduced); (b) freeze maps are
   self-anchored, no external digest; (c) v41–v56 predecessor links are not checked at
   all; (d) CI does not run v41–v57 verifiers/tamper, only a v57 builder check; (e)
   `check-iccr2-status.py` never touches certificates (only string-contains "v57");
   (f) no committed record of the detached check-all run. So the "v1–v57 FROZEN /
   VERIFIED" and "v41–v57 issued with predecessor links PASS (v57 verifier/tamper)"
   claims are stronger than what is actually enforced.

---

## Reproduction appendix

```bash
# 1. state flip / docs-only commit
git show f69aa1b4:audit/iccr2/STATUS.json | python3 -c \
  'import json,sys; d=json.load(sys.stdin); print(d["final_target"], d["gates"])'
git show --stat 20763546
git show 20763546 -- audit/iccr2/STATUS.json scripts/check-iccr2-status.py
git show f69aa1b4:audit/iccr2/FINAL-AUDIT.md | sed -n '1,8p;20,30p'
git diff --stat f69aa1b4 e842b4a9

# 2. nonclaims: 173 entries / 161 unique / never-verified ids
python3 - <<'PY'
import json,glob,re,collections
d=json.load(open('audit/iccr2/STATUS.json')); nc=d['nonclaims']
print('entries',len(nc),'unique',len(set(nc)))
v=set(); n=collections.defaultdict(list)
for f in glob.glob('audit/iccr2/phase*/CLAIMS.json'):
    p=int(re.search(r'phase(\d+)',f).group(1))
    for c in json.load(open(f))['claims']:
        (v.add(c['id']) if c['status'].startswith('VERIFIED') else n[c['id']].append(p))
never=sorted(k for k in n if k not in v)
print('never verified later:',len(never),'of',len(n))
print([k for k in never if k in ('native_capability_enforcement','task_start_capability_enforcement','material_shortage_replanning','authorization_boundary_completeness')])
PY

# 3. contradictions / missing evidence (grep spot checks)
grep -rn "duplicate delivery" audit/iccr2            # only ACCEPTANCE.json:71
grep -rni "fast" audit/iccr2/phase*/REPORT.md audit/iccr2/phase*/PREREG.md
grep -rn "post.sync\|post-sync" audit/iccr2 docs/iccr2  # phase1 negative evidence + DRAFT contract
grep -rn "poie-plan\|poie_plan" audit/iccr2/phase*/REPORT.md audit/iccr2/phase*/PREREG.md
grep -ni "wear" audit/iccr2/phase29/REPORT.md audit/iccr2/phase35/REPORT.md audit/iccr2/phase54/REPORT.md audit/iccr2/phase78/REPORT.md
grep -ni "maintenance\|repair\|wear" audit/iccr2/phase15/REPORT.md audit/iccr2/phase30/REPORT.md audit/iccr2/phase31/REPORT.md audit/iccr2/phase103/REPORT.md
grep -rn "171" audit/iccr2/FINAL-AUDIT.md
grep -n "current main" docs/status/poieweave-capability-matrix.md
grep -n "native lifecycle/capability enforcement\|v1–v57 certificate" docs/status/poieweave-capability-matrix.md

# 4. status checker semantic test (isolated /tmp copy; no repo writes)
#    copy scripts/check-iccr2-status.py, STATUS.json, DECLARATION/FINAL-AUDIT/REPORT,
#    phase113/ACCEPTANCE.json, phase*/CLAIMS.json into /tmp/iccr-status-test
#    then (a) set every bullet+mandatory evidence to ["phase113"], (b) replace all
#    bullet texts with "redefined dummy bullet" and mandatory with dummy 0..7,
#    run: python3 /tmp/iccr-status-test/scripts/check-iccr2-status.py
#    -> "ok iccr2 status: 113 phases, 173 nonclaims, gates COMPLETE (SCOPED)", exit 0

# 5. certificate freeze deletion / predecessor test (isolated /tmp copy)
#    copy verify-canonical-claim-certificates-v41.py, index-v41, phase3/historical/
#    v41-certificate-hashes.json, experiments/certificate-canonical-*-v41
#    (a) remove first entry from index_v41 + its hash -> verifier prints "frozen: 40", exit 0
#    (b) remove index entry only -> "frozen: 39", exit 0
#    (c) rewrite one cert predecessor.path to experiments/DOES-NOT-EXIST/... and
#        rewrite its hash in the freeze map -> "frozen: 41", exit 0

# 6. current verifiers pass (what the repo actually enforces now)
python3 scripts/check-iccr2-status.py
for n in $(seq 41 57); do python3 scripts/verify-canonical-claim-certificates-v$n.py; done
```

## Limitations

- Read-only; I did not re-run the Rust test suite or `check-all.sh` (the full suite is
  outside the status/history audit scope). Findings are based on committed artifacts,
  source inspection and local execution of the status and certificate verifiers.
- I did not access GitHub / CI logs; the CI statements above are about what
  `.github/workflows/ci.yml` actually invokes. The claim that main CI passed at
  `e842b4a9` is not independently verifiable from the repository.
- The 13-bullet table is a conservative minimum of identified gaps, not an exhaustive
  re-derivation of every bullet (some bullets have multiple evidence components; the
  table lists the clearest missing component per bullet). Bullets marked
  "partial/arguable" are so noted; the BLOCKER findings B1/B2/B3/B5 do not depend on
  them.
- "Never verified later" means no later phase's `CLAIMS.json` has a VERIFIED claim with
  the same id; some entries are nonetheless semantically superseded by a differently
  named claim (M3). That semantic judgement is mine and is listed with examples.
