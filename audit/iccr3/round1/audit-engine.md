# ICCR-III Gate 0 — Engine / Ontology / Certificate Audit (Round 1)

Date: 2026-12-18. Baseline: `main e842b4a9` (clean tree; `git rev-parse HEAD`
`e842b4a9447acfa1965de57f61ccb9b42b8f931f`).
All `file:line` references below are to the baseline `e842b4a9` tree. The
working tree concurrently contains other ICCR-III audit corrections (CI adds
4 lines after `.github/workflows/ci.yml:54`, `scripts/check-all.sh` adds 2
lines); those edits do not change the findings or the baseline code cited.

Scope: `crates/poie-viability/src/engine.rs`, `engine`/`survival` support code,
`crates/poie-ontology/src/{model,identity,units}.rs`, v57 certificate builder /
verifier / tamper control / index, and representative `poie-viability` and
`poie-iccr` tests. Read-only; the only repository file written is this report.
The temporary probe crate used to print checkpoint/resume state was created
outside the repository at `/tmp/poie_probe` and compiled into the existing
`target/` build directory.

```
python3 scripts/check-experiment-replays.py                       -> exit 0
  "OK: 467 CI experiment paths exist; 254 generated artifacts are replayed"
python3 scripts/verify-canonical-claim-certificates-v57.py        -> exit 0
  "ok v18 certificates: 41"     (sic; prints v18 for v57)
python3 scripts/build-canonical-claim-certificates-v57.py --check -> exit 0
  "ok v57 certificates: 41"
cargo test -p poie-iccr --test canonical_bridge \
  native_creation_resume_matches_uninterrupted_execution           -> 1 passed
```

Severity key: **CRITICAL** = invalidates a specifically cited Gate component;
**HIGH** = cited evidence/verifier does not establish what it claims, or a
general soundness hole; **MEDIUM** = real mismatch/accounting gap; **LOW** =
hygiene.

## Verdict

The v57 certificate files are byte-deterministic and hash-self-consistent, and
the engine is a real event loop rather than a return-`PASS` stub. But the
independent verifier and "replay" field verify hashes and a CI-citation lint
only, not execution or claim content. More importantly, the checkpoint/resume
path loses native asset-creation/lifecycle state, drops the resumed interval's
energy/resupply accounting, and resumes onto a **failed** occupied robot after
an "automatic substitution". At least the ICCR-II Gate 1
`crash/resume creation equivalence` claim and the Gate 2 "automatic robot
substitution" claim are not supported by the tests the repository cites.

---

## BLOCKER / CRITICAL findings

### E1 — Resume discards all native asset state changes and all creation/lifecycle traces; the only resume-equivalence test is vacuous

`resume_engine_with_authorization_inner` does, in this order:

1. `let mut committed = current.clone();` (engine.rs:2693)
2. `apply_plans(&mut committed, &mut committed_inventory, checkpoint.completed_plans, ...)` (2695-2700)
3. `apply_all_step_materials(checkpoint.at_s, &mut current, &mut committed_inventory, &mut running, ...)`
   (2710-2722). This is what creates/commissions/repairs/scraps assets and applies
   wear; it mutates **`current`**.
4. `apply_plans(&mut committed, &mut committed_inventory, &running.plans, ...)` (2731)
5. `current = committed;` (2740) — **overwrites the `current` that step 3 mutated**
   with the clone taken before step 3.

Because step 3 is given `&mut Vec::new()` for `created`, `commissioned`,
`lifecycle`, `health_changes`, `occupancy` and `scrapped` (2716-2721), and the
resume path never calls `record_created_assets_trace`, `record_health_changes_trace`
or `record_occupancy_traces`, the returned outcome has:

- no created/commissioned/repaired asset in runtime state,
- no `asset_created` / `asset_lineage` / `asset_health` / `resource_occupied`
  trace entries for any step executed after the checkpoint, and
- no record in `final_inventory` that a process output named
  `equipment-verified-<kind>` was produced (that inventory entry is the only
  residue of asset creation).

`apply_all_step_materials` also ignores step end times: it collects every step
not yet in `applied_steps` (engine.rs:1614-1620) and is called with
`checkpoint.at_s`, so all remaining steps' materials are committed at the
checkpoint instant, not at their scheduled `end_s`.

The cited test `native_creation_resume_matches_uninterrupted_execution`
(crates/poie-iccr/tests/canonical_bridge.rs:1701-1845) cannot see any of this:

- its "uninterrupted control" is run with the **same** `options` containing a
  `robot-m1` failure at 15 s (lines 1774 and 1833), so the control also blocks
  at 15 s and never reaches `make-press`;
- the assertions compare only `resumed_created == uninterrupted_created`
  (both 0), `created_events` (0) and lineage over an empty `asset_lineage`
  (1836-1844). No inventory, health, status, timing or termination comparison
  exists.

Reproduction (copy test to a scratch crate that path-depends on
`crates/poie-iccr`; `/tmp/poie_probe` was used here), add `eprintln!` after
`let checkpoint = checkpoint.expect(...)` (canonical_bridge.rs:1784) and after
line 1829, then:

```
cd /tmp/poie_probe
CARGO_TARGET_DIR=/Users/hao/Documents/poieweave/target \
  cargo test --test probe native_creation_resume_matches_uninterrupted_execution -- --nocapture
```

Observed:

```
CHECKPOINT at=15 inv={"electric-energy":0.0,"ore":1.0,"steel":1.0} completed=["t0"] unfinished=["t1","t2","t3"] trace_len=3
RESUMED term=CompletedHorizon survived=45 inv={"electric-energy":0.0,"equipment-verified-press":1.0,"ore":0.0,"part":1.0,"steel":0.0} trace_len=4
RESUMED trace_asset_created_count=0
RESUMED resources=["robot-m1","robot-m2","robot-m1","robot-m2","robot-m1","robot-m2"]
RESUMED trace=[("resource_occupied",...),("resource_released",...),("failure:robot-m1",...),("replan_completed:resume-native",...)]
UNINT term=Blocked("repair interrupted at 15s: robot-m1 failed") survived=15 inv={"electric-energy":0.0,"ore":1.0,"steel":1.0} trace_len=3
test native_creation_resume_matches_uninterrupted_execution ... ok
```

So the "resumed" run reports `CompletedHorizon`, produced `part` and
`equipment-verified-press`, and executed `make-press` (a `creates_assets`
process), yet the trace contains zero `asset_created` entries and
`rehydrate_created_assets(&resumed.trace)` returns 0 (equal to the blocked
"control"). The test passes only because both sides created nothing.

This invalidates the ICCR-II Gate 1 bullet *"crash/resume creation equivalence"*
and any claim that the resumed state equals uninterrupted execution. It is also
consistent with the already-listed nonclaims
`crash_resume_equivalence` / `checkpoint_resume_creation_dedup` — those should
not have been counted as scoped acceptance work.

---

### E2 — A failed occupied asset is never rejected at execution; "replan to robot-m2" still requires and uses the failed robot-m1

`enforce_step_capabilities` (engine.rs:1338-1393) checks `usable_provider`
(status + health + provides, 1319-1325) only for `requires_capabilities`.
For `process.occupies` it checks only **numeric capacity**:

```rust
// engine.rs:1379-1391
for occupied in &process.occupies {
    if let Some(asset) = model.assets.get(occupied) {
        if asset.capacity < required_capacity { return Err(...capacity_missing...); }
    }
    if model.assets.contains_key(occupied) && !used.contains(occupied) {
        used.push(occupied.clone());
    }
}
```

There is no `status == Available` / health test for occupied assets, so a
`Failed` robot, tool or bus that is only an `occupies` entry is "used" by steps.
(Capability-only assets are caught, but any plain occupied equipment is not.)

The resume/replan path makes this observable:

- `start_explicit_repair` computes
  `required = process.occupies - task.robot_alternatives` and
  `alternatives = [task.robot_alternatives]` (engine.rs:1826-1834), and the
  scheduler always picks **every required + one alternative** (scheduler.rs:121-147).
- `resume_engine_with_authorization_inner` replaces the task's
  `robot_alternatives` with `proposal.task_robots[task_id]` (engine.rs:2449-2452).
- With the original task `occupies = ["robot-m1"]` and proposal robots
  `["robot-m2"]`, `required` becomes `["robot-m1"]` and `alternatives` becomes
  `[["robot-m2"]]`; the scheduler therefore chooses **both** `robot-m1` (failed)
  and `robot-m2`. The failed robot is never excluded.

Reproduction: a copy of `crates/poie-viability/tests/n21r_checkpoint.rs` whose
`root()` points at the repo, with one `eprintln!` after
`let resumed = resume_engine_with_authorization(...)` in
`native_checkpoint_resume_replans_unfinished_b_only` (line 181):

```
cd /tmp/poie_probe
CARGO_TARGET_DIR=/Users/hao/Documents/poieweave/target \
  cargo test --test n21r_probe native_checkpoint_resume_replans_unfinished_b_only -- --nocapture
```

Observed (after `robot-m1` failed at 9000 s and proposal chose `robot-m2`):

```
N21R RESUMED term=CompletedHorizon survived=19800
  trace=[("resource_occupied", []), ("resource_released", []),
         ("failure:robot-m1", []), ("replan_completed:g", ["robot-m1","robot-m2"])]
CANONICAL_RESULT {"completed":true,"survived_s":19800,"failed_robot_m1":true,...,"robot_B":"robot-m2"}
```

The same is visible in E1's probe (`RESUMED resources=[..., "robot-m1",
"robot-m2", ...]`). The existing tests do not catch it:
`native_checkpoint_resume_replans_unfinished_b_only`
(n21r_checkpoint.rs:181-189) checks only termination, `survived_s` and energy;
`automatic_robot_substitution_within_preauthorized_policy`
(n21r_checkpoint.rs:192-229) only checks termination and that
`robot-m1` remains Failed. Neither asserts the resumed step's resources.

This falsifies the ICCR-II Gate 2/6 "automatic robot substitution" and
"selected-robot-failure interrupts" scoped claims once a replan is involved,
and is a general enforcement hole: a model author can put any equipment in
`occupies` and keep using it after it is `Failed`.

---

## HIGH findings

### E3 — Energy generation is hardcoded to asset id `pv-1` and process id `recharge-energy`, and process outputs of `electric-energy` are subtracted instead of added

`apply_energy_interval_ledger` only generates if a literal asset `pv-1` exists
and is `Available`, using a literal process `recharge-energy` found by id:

```rust
// crates/poie-viability/src/survival.rs:1021-1029
let process = model.processes.iter().find(|process| process.id == "recharge-energy")?;
let output = process.outputs.iter().find(|output| output.resource == "electric-energy")?;
...
// survival.rs:1061-1068
if model.assets.get("pv-1").is_some_and(|asset| asset.status == AssetStatus::Available) {
    if let Some(raw_j_per_s) = recharge_j_per_s(model) { ... }
}
```

Separately, both step-material implementations special-case `process.outputs`
for `electric-energy` as a **consumption**:

```rust
// engine.rs:1644-1655 (apply_all_step_materials) — same at 1725-1736
for flow in &process.outputs {
    if flow.resource == "electric-energy" {
        let available = inventory.get(&flow.resource).copied().unwrap_or(0.0);
        if available + 1e-9 < flow.si { return Err("insufficient electric-energy at step completion".into()); }
        *inventory.entry(...).or_insert(0.0) -= flow.si;
        energy_ledger.process_j += flow.si;
        continue;
    }
    ...
}
```

Consequences:

- A model that supplies energy via a process output without literally naming
  asset `pv-1` / process `recharge-energy` silently gets zero generation. In
  `scenarios/base-08/model.toml`, `recharge-energy` has
  `outputs = [{ resource = "electric-energy", quantity = "20 kWh" }]` and
  `occupies = ["pv-1"]`; running that process as a step would *subtract* 20 kWh
  (and require 20 kWh already present) rather than add it. The only working
  generator is the id-match branch in `survival.rs`.
- This is a fixture-specific success path in the "canonical" engine and makes
  the Gate 1 requirement "typed hypergraph; energy as resource flows; all
  transitions engine-executed" not met for energy. Energy conservation evidence
  (`engine.rs:4201-4230`) only holds for models shaped like Base-08.

Reproduction (static): the `grep` below has exactly the two id literals in the
viability crate's energy logic; rename `pv-1` in a copy and the interval ledger's
generation branch is dead.

```
grep -n '"pv-1"\|recharge-energy' crates/poie-viability/src/survival.rs \
  crates/poie-viability/src/engine.rs
```

(No renamed-model execution was run in this read-only round; the code path is
unconditional.)

---

### E4 — The v57 "independent verifier" checks hashes only; claim statement, claim list, classification, scope and the "native observatory" are not checked; the tamper control exercises only five hash fields

`scripts/verify-canonical-claim-certificates-v57.py:15-29` reads only:
schema/version/status, `successor_classification`, `engine.source` hash,
`runner.source` hash, `experiment.expected` hash, `models[].sha256`,
`source_environment[].sha256`, `predecessor.path`/sha, and the `replay` object.
It never reads or compares:

- `claims`, `claim_statement`, `claims_sha256`,
- `canonical_classification`, `scope`, `semantics`, `verifier`,
- `native_task_resource_observatory.path` / `.sha256` (see E6),
- `runner.binary`, `experiment.path`, the experiment's `models` list against
  `s2-evidence-inventory.json`,
- index completeness / uniqueness (it only loops over the supplied
  `idx["certificates"]`; an index with 0 or 1 entries passes as long as each
  remaining entry is self-consistent).

The tamper control
`scripts/check-canonical-claim-certificate-tamper-v57.py:15-21` mutates only
`experiment.expected_sha256`, `engine.sha256`, `models[0].sha256`,
`predecessor.sha256` and `replay.output_sha256`. Editing `claim_statement` or
`claims` (e.g. rebinding certificate C56's statement to C57's) is invisible to
`verify-canonical-claim-certificates-v57.py` as written. The builder
`--check` path would regenerate those fields from the inventory and catch an
edit, but `scripts/check-all.sh:73,121` is the only place that invokes the
verifier/tamper pair; `.github/workflows/ci.yml` does **not** run
`verify-canonical-claim-certificates-v57.py` or
`check-canonical-claim-certificate-tamper-v57.py` (only
`build-canonical-claim-certificates-v57.py --check` at lines 1056 etc.).
Thus the "independent verifier" and "tamper controls" evidence cannot detect
semantic rebinding, and the CI path that does check is the same script that
generates the certificate.

`verify...v57.py:31` also prints `ok v18 certificates` (copy/paste from v18),
and the variable for the predecessor index is named `v26` (line 15).

Minimal reproduction (inspection):

```
grep -n 'claims\|claim_statement\|claims_sha256\|canonical_classification\|native_task_resource' \
  scripts/verify-canonical-claim-certificates-v57.py scripts/check-canonical-claim-certificate-tamper-v57.py
# -> only build...py mentions those fields; verify/tamper have no reads
grep -n 'verify-canonical-claim-certificates-v57\|tamper-v57' .github/workflows/ci.yml
# -> no output
```

---

### E5 — The certificate `replay` value is the output hash of a static CI-citation checker, not a replay of the experiment or runner

`build-canonical-claim-certificates-v57.py:47-51`:

```python
def replay():
 r=subprocess.run(["python3","scripts/check-experiment-replays.py"],...)
 out=r.stdout+r.stderr
 return {"command":"python3 scripts/check-experiment-replays.py",
         "output_sha256":hashlib.sha256(out).hexdigest(),"exit_code":r.returncode}
```

and the verifier recomputes exactly that (verify...v57.py:11-13,29). But
`scripts/check-experiment-replays.py:47-78` only reads
`.github/workflows/ci.yml`; it checks that cited paths exist and that every
generated `REPORT.md`/`raw/*` is mentioned somewhere in CI. It executes no
runner, reads no `expected.txt` diff, and reads no `raw/` output. Running it
today prints `OK: 467 CI experiment paths exist; 254 generated artifacts are
replayed` with exit 0 without compiling anything.

Actual per-experiment execution is separate CI steps (240 `diff experiments/`
occurrences in `ci.yml`, e.g. 509-512 for `s2-canonical-c5`), and those step
definitions are not hashed into the certificate. The certificate field named
`replay` with `"command": "python3 scripts/check-experiment-replays.py"` and
`exit_code: 0` therefore attests a **static citation lint**, not that the
canonical engine reproduced `expected.txt`. The tamper control mutates only
this `output_sha256` (tamper...v57.py:15), so it tests that the lint output
changed, not execution.

Reproduction:

```
python3 scripts/check-experiment-replays.py          # exit 0, no cargo executed
grep -n '"replay"' experiments/certificate-canonical-c56-v57/certificate.json
```

This is the "checks that only verify structure not execution" gap at the
certificate layer. It does not by itself make the expected bytes false (CI
does run the 240 diffs), but the 41 v57 certificates do not bind that
execution; a reader treating `replay.exit_code: 0` as evidence of replay is
over-reading it.

---

### E6 — v57 semantics text and the "native task resource observatory" are not what the certificate actually binds

1. `SEMANTICS` / certificate `semantics` says *"v57 adds canonical scrap-step
   material recovery flows"* (build...v57.py:43,61). The v57 commit
   `6e095871` only adds a `scrapped_assets` output field and plumbing; the
   actual recovery flow (`scrap_assets_for_step` adding recoveries to
   inventory) was introduced by v56 commit `e5b36da0`. `git show --stat
   6e095871` confirms engine.rs changes are record-only; the scrap tests
   (`engine_scrap_recovers_material...`, `lifecycle_export.rs`) were already
   present/added around v56.
2. The v57 commit also changes
   `crates/poie-iccr/src/lifecycle_export.rs` (and its test) — the
   "outcome-only scrap distinction" the certificate semantics/README names.
   That file is **not** in `RUNTIME` (build...v57.py:42) and not in any
   certificate's `source_environment`; `engine.sha256` only covers engine.rs.
   Likewise no ICCR crate source is hashed.
3. `native_task_resource_observatory` is set to
   `{"path":"audit/phase15/manifest.json","sha256":...}` (build...v57.py:55)
   for all 41 certificates and the generated README calls it "native group
   evidence". That manifest is a frozen snapshot with
   `baseline = b6a4b605f0d3a0449525731cb729f1c1452e4c71`, 140 files all under
   `audit/phase15/`, and contains no occurrence of `scrap`, `v57`,
   `s2-canonical` or `canonical_bridge` (verified with Python). It is not
   evidence for the S2 claim experiments or for scrap recovery. Its sha256 is
   also not checked by the v57 verifier, and it is not in `source_environment`.
   The module-level `N15_MANIFEST` constant (build...v57.py:41) is never used
   (the path is repeated as a literal at line 55).

Reproduction:

```
git show --stat 6e095871 | head -40
git show 6e095871 -- crates/poie-viability/src/engine.rs | grep '^+.*scrap'
python3 - <<'EOF'
import json
m=json.load(open('audit/phase15/manifest.json'))
print(m['baseline'], len(m['files']), any('scrap' in f['path'] for f in m['files']))
EOF
```

---

### E7 — Native lifecycle side effects are global, identity-unbound and unpredicted by the planner; explicit-group plans are placeholders

The executor applies several side effects to **every** matching asset in the
model, not to a selected/used asset:

- `scrap_assets_for_step` (engine.rs:1564-1571) selects **all** assets with
  `asset.kind == spec.kind` and status `Failed | Unknown`, removes each, and
  adds `recoveries` **per asset** to inventory (1572-1577). It also strips
  their providers.
- `repair_assets_for_step` (engine.rs:1522-1527) restores **all** assets of
  `spec.kind` in `Failed | Degraded` to `Available` and sets each health to
  `spec.restore_health` (1530) for one process run.
- `commission_assets_for_step` (engine.rs:1493-1498) moves **all** `Unknown`
  assets of matching kinds to `Available`.
- `apply_step_wear` (engine.rs:1405-1412) decreases health of **all** assets
  whose `provides` intersects any required capability plus all `occupies`,
  not just the provider actually selected by `enforce_step_capabilities`
  (which picks `providers.sort_by(|l,r| r.id.cmp(&l.id))`, 1355) — an unused
  spare provider degrades on every step.

The closure planner models none of this. `State::initial` (closure.rs:135-150)
only builds usable assets and accepted lots; `run_process` (373-418) only
consumes inputs, applies `process.outputs`, increments time and pushes a step;
`ensure_capability` (421-461) never checks health/wear; there is no handling of
`asset_creations`, `commissions`, `process_repairs`, `process_scraps`,
`process_scrap_recoveries`, `process_wear`, capacity, quality or authorization.
So a `scrap-press` process whose `Process` outputs only `marker` (as in
canonical_bridge.rs:3713) yields `steel` 2 from `process_scrap_recoveries` that
the planner cannot derive; the test hardcodes the sequence
`["scrap-press","make-part"]` (3778) to make it succeed. A multi-failed-press
model would give unbounded per-asset recovery with no plan-side accounting.

For explicit repair groups, `start_explicit_repair` does not call `analyze` at
all; it sets every plan's `remaining_inventory: planning_base.clone()` (1850)
and `StepAction::Restore(group.restoration_target)` for every step
(1821-1825). Therefore `apply_plans` deltas are always zero for explicit
groups; real material changes happen only in `apply_due_step_materials`. The
`Plan` records, `witness` and `serve` data in trace are not an executable
plan of the run. This is a planner/executor contract mismatch and a source of
unpriced assets/resources (alongside E1's resume re-application).

Reproduction: the existing scrap test passes with the hardcoded order; inspect
that no closure/`analyze` call exists in `start_explicit_repair`
(`grep -n 'analyze' crates/poie-viability/src/engine.rs` -> only `start_repair`
at 1212 and initial service selection at 3099).

---

## MEDIUM findings

### E8 — Resume ignores elapsed-window energy load/generation and future resupplies

The whole resume function (engine.rs:2136-2821) never calls
`apply_energy_interval_ledger` and has no handling of `Resupply` events;
`RepairCheckpoint` (554-579) stores `remaining_failures` but no remaining
resupply schedule. The only energy returned is `resume_energy_ledger` filled by
`apply_all_step_materials`' `process_j` (2709-2721); `generated_j`,
`load_j`, `curtailed_j` remain 0 and the `replan_completed` trace hardcodes all
energy fields to 0.0 (2800-2812). A resumed run under `load_kw > 0` or with
PV/resupply therefore diverges from an uninterrupted run, independently of E1.

`grep -n 'apply_energy_interval\|Resupply' <(sed -n '2136,2821p' ...)` gives no
match except constant 0.0 fields.

---

### E9 — Rehydration loses verified status/capability verification and the actual health boundary

`rehydrate_created_assets` (engine.rs:2896-2946) always recreates created
assets as `AssetStatus::Unknown` with `capability_verification: BTreeMap::new()`
(2911-2924), while `create_assets_for_step` may create them as `Available`
with `capability_verification` from the model when
`verified_on_completion` is true (1451-1463) and registers their providers
(1467-1471). Rehydration therefore revives a verified, provider-capable asset
as an unverified, unusable one (providers map is also populated for it at
2906-2908, so `enforce_step_capabilities` will select it and then reject on
verification/status). The `asset_created` trace encodes only id/kind/process/
provides (2957-2958); status and verification are not recorded, so no
rehydration can restore them.

`asset_health` entries record only the health value (3029) and rehydration
sets `min_health: 0.0` and takes `min(existing.health)` (2927-2937), so a
degraded/failed boundary derived from `min_health` is not reconstructible.
`asset_lineage` is rebuilt only for children present in `assets` (2938-2944).

Used by resume (2191) and by the cited `created_assets_are_rehydrated_idempotently_from_trace`
(canonical_bridge.rs:473-507), which only checks existence/idempotence and
lineage, not status/verification/health.

---

### E10 — Blocked / incomplete outcomes silently return a zero energy ledger even after flows were accrued

`run_engine_inner` returns `energy_ledger: Default::default()` for every
non-completed path even when `energy_ledger` already accumulated flows:
initial blocked (3158-3159), initial incomplete (3167-3168), blocked at repair
start (3236-3237), incomplete (3245-3246), energy depletion after interval
accounting (3319-3325), step-material failure (3342-3348), repair-completion
`apply_plans` failure (3478-3485), interruption (3812-3823), horizon depletion
(3847-3854). The trace still carries per-event energy fields, but the
structured `EngineOutcome.energy_ledger` is zero and cannot reconcile the
outcome. `energy_decomposition.rs` itself states "engine ledger reconciliation
is not established" and `net_j()` has no resupply term, so the joint energy
ledger test (engine.rs:4201-4230) works from trace sums only, not from
`EngineOutcome.energy_ledger`.

---

### E11 — ReplanAuthorization is a plain SHA-256 over a public constant, not a signature; verify does not bind an issuer key

`ReplanAuthorization::signature_for` (engine.rs:927-932) hashes
`b"poie-n21rh-research-issuer-key\x1f"` + signing text with SHA-256. The key is
in source and `issue` always uses issuer `"research-issuer"`; `verify`
(967-1002) checks `issuer_id == "research-issuer"`, the digest, checkpoint and
proposal bindings, scope and expiry, but there is no public-key or secret
anchor. Any caller who can construct a proposal can compute a valid
`ReplanAuthorization` (the tests do this via `ReplanAuthorization::issue`).
The comments call this "research simulation control", so it is not a claim of
production authorization, but it is also not an authentication boundary; the
v56 `forged_authorization_is_rejected` test only changes signature bytes.
Also, `verify` never checks `issued_at_s <= now_s` or that `expiration_s` is
within a sane range (only `expiration_s < now_s`).

---

### E12 — Process outputs named `electric-energy` are also counted as consumption (detail of E3)

Apart from E3, this means the "energy" special case in `apply_all_step_materials`
and `apply_due_step_materials` rejects any process that returns electric
energy unless the inventory already holds that much. This affects native
`recharge-energy`-like steps in any explicit repair group that includes them;
there is no test of a step whose output is `electric-energy`.

---

## LOW / hygiene

- `std::env::var("POIE_DEBUG_STEP")` debug branches print internal state to
  stderr inside the engine (engine.rs:1698-1700, 1763-1769). Stdout/expected
  outputs are not affected, but behavior is environment-dependent under
  logging; remove or gate behind `cfg(test)`.
- `build-canonical-claim-certificates-v57.py:41` defines unused
  `N15_MANIFEST`; line 55 repeats the literal.
- `build...v57.py:57` iterates only `v56map` and `next(...)` assumes each
  claim matches exactly one experiment; an inventory claim with two
  experiments silently picks the first. `claims` list from inventory is
  `["C56"]` etc.; no check that `claim["statement"]` still matches
  `claims-ledger.zh-CN.md` (only the whole-file hash is recorded and the
  verifier does not compare it — see E4).
- `verify-canonical-claim-certificates-v57.py:31` prints `v18`; `v26` naming
  (line 15).
- `check-canonical-claim-certificate-tamper-v57.py:13-20` mutates the tracked
  certificate in place and restores in `finally`; an interrupted tamper step
  or a read-only checkout fails, and running it concurrently with verification
  can observe the temporary bytes.
- `energy_decomposition.rs:2-3` explicitly disclaims ledger reconciliation;
  `EngineOutcome.energy_ledger` on completed runs omits `resupply_j`, so a
  reconciliation against `final_inventory` needs trace fields (as the test
  does), not the ledger struct.
- Process-global mutable trust/identity state (`IDENTITY_TOKENS`,
  `TRUSTED_CHOICE_SETS`, `CONSUMED_AUTHORIZATIONS`,
  `IDENTITY_VERIFIER`, engine.rs:818-828) is shared by all runs and threads.
  Tests call `clear_identity_registry_for_research` etc.; concurrent tests or
  callers using the library can leak authorization/trust between runs.

---

## Things that checked out

- **v57 hash chain is internally consistent and deterministic.** All 41 v57
  certificates match v56 claim set; only `engine`, `source_environment`,
  `predecessor` and `semantics` differ from v56 (script compares JSON). The
  `--check` rebuild is byte-identical (`ok v57 certificates: 41`),
  `verify...v57.py` exits 0, and `check-experiment-replays.py` exits 0.
- **All 41 v57 experiments' `expected.txt` paths are referenced in CI** next
  to `cargo run` + `diff` steps (checked with a script: 0 missing; 240
  `diff experiments/` occurrences), so the expected outputs are re-executed
  in CI even though the certificate's `replay` field is only the static
  lint (E5).
- **Claim text/hash spot check:** C56 certificate `claim_statement`,
  `claims` and `claims_sha256` equal the row in `claims-ledger.zh-CN.md` and
  SHA-256 of that file
  (`b5a41a8d...`); the 41-index summary lists the expected 41 claims.
- **Atomic plan application:** `survival::apply_plans` (survival.rs:856-891)
  computes net inventory and rejects negative values before committing or
  restoring statuses; unit tests cover this (survival.rs:2527-2585).
- **Checkpoint integrity checks:** `load_checkpoint`/`verify_checkpoint_file`
  (engine.rs:716-754) check schema, execution id, recomputed state hash and
  trusted ledger membership; `RepairCheckpoint::canonical_state_bytes`
  (591-684) covers the listed recovery fields and rejects non-finite floats.
  (Whether those fields are *complete* for correct resume is the issue in
  E1/E8.)
- **Core event ordering and boundary logic** are implemented explicitly:
  resupply-before-failure at a shared timestamp (engine.rs:3561-3687),
  horizon completion boundary (`>= horizon - 1e-9`, 3540-3560), initial
  repair interruption, per-task predecessor validation for explicit groups
  (1784-1798), and typed termination (`EngineTermination`).
- **Wear and capability enforcement on the main path** are real: `usable_provider`
  checks status, `provides` and health vs `min_health` (1319-1325);
  `enforce_step_capabilities` checks capability provider availability,
  authorization, identity token, lot quality and occupied capacity
  (1338-1393); wear is applied at step boundaries and can fail assets
  (1395-1430). This covers *capability providers*; the gaps for `occupies`
  are E2.
- **Failure-interruption dependency sets** are derived from the scheduled
  resources and the witness providers' upstream closure (`derive_witness`
  1151-1195, `start_repair` 1252-1260, `start_explicit_repair` 1892-1900)
  and covered by engine tests for selected/unselected robot, upstream
  dependency and required-tool failure (engine.rs:4045-4125).
- **v57 change is outcome-record-only**: `git show 6e095871 -- engine.rs`
  adds `scrapped_assets` to `NativeEngineOutcome`, threads it into
  `scrap_assets_for_step`/`apply_*_step_materials`, and does not alter the
  inventory/asset transition arithmetic; the legacy `run_engine` path is
  unaffected by the new field. The semantic overstatement is in the
  certificate text (E6), not a hidden outcome change.

## Bottom line for Gate 0

ICCR-II scoped acceptance cannot be used as a baseline for Gate 1 without
qualification. Blocking corrections for the engine/certificate lane:

1. fix E1 (resume must not discard `apply_all_step_materials` state; tests must
   compare an actually uninterrupted control, and inventory/health/status/trace,
   not just `created` count);
2. fix E2 (enforce `status == Available`/health for `occupies`, and make
   `task_robots` replace `occupies` rather than become an extra alternative;
   add resource assertions to resume tests);
3. either remove E3's id hardcoding or explicitly scope energy claims to
   Base-id models; add non-`pv-1` generator test;
4. make v57 verifier check claim content/completeness and make replay run or
   explicitly bind the executing CI steps; validate `native_task_resource_observatory`
   and include changed ICCR source (`lifecycle_export.rs`) in the environment
   hashes; correct the "v57 adds scrap recovery" text.

Remaining engine gaps (E7-E12) should be filed against Gate 1 (unified state
space, planner/executor agreement, resource causality, energy accounting),
not treated as covered by the existing scoped bullets.
