# ICCR-III Round 9 — Independent Read-Only Review of Gate 0 Fixes

Checkout: `main` @ `108a7c45`; reviewed range `e842b4a9..108a7c45` (rounds 1–8).
Scope: `capacity_exact`, `production_plan`, `exact_plan`, `model_graph`,
`temporal_replan`, `iccr-user-run`, `iccr-plan-check`, checkers/docs.

Method: read the diff and current sources; ran the targeted unit/integration
tests; ran throwaway Rust/TOML probes from `/tmp` linked against the built
crate (not committed); ran `scripts/check-iccr3-status.py`,
`check-iccr2-status.py`, `check-certificate-chain.py`, `check-claims.py` (all
pass). No repository file was modified for the probes.

## Verdict

Gate 0 is correctly still **PARTIAL**; no gate 1–13 overclaim found. Most
round-2/3 claims hold. However, four **reproducible correctness defects remain
in claimed fixes (BLOCKERs below)**, one pre-existing `capacity_exact`
soundness bug is unrecorded and mischaracterised as harmless, and
`FINDINGS.md` is stale about what is still open. `round8/REPORT.md` is
accurate: only audit docs merged (diff has no code), E1 remains open, and the
test counts (ICCR 260, library 988, total 1004) match the source tree.

## Claim check

| Claim / area | Result |
| --- | --- |
| F1 `capacity_exact` energy dominance | **Holds.** `best_energy` replaces `visited`, stale pops skipped, dominance is sound for step-optimality (`capacity_exact.rs:84-91,143-150`); regression passes. |
| F2 `capacity_exact` free capability | **Holds as stated** (grant requires positive `equipment_output`, `:134-139`). Residual: grant is still tied to “any output”, not to the kind that provides the capability. |
| R2 `iccr-user-run` postcondition/exit | **Holds.** `executed = CompletedHorizon && target_met`, non-zero exit otherwise (`iccr-user-run.rs:110-131`). Blocked run exits 1. |
| R2 `production_plan` unverified/rollback/budget/auth | **Holds for the five regressions**, but the rollback snapshot omits `visiting` and `ensure_equipment` leaks `equipment:<kind>` on `Unreachable` (`production_plan.rs:146-162,180-211`), a latent false-`Unreachable` path. Creation outputs are not checked against `allowed_equipment_kinds` (`:132-142`): an authorized recipe can create a disallowed kind (probe: `Ok([make-robot])` with allowed kinds `{press}`). |
| R3 `exact_plan` BFS/equipment/health/order | **Mostly holds** (BFS by unit-cost runs is step-optimal; `requires_equipment`, health, order are enforced). **BLOCKER B-2** in `settle`. `ExactOutcome::Feasible` is now dead code. |
| R4 `model_graph` projection | **Partial; introduces unsoundness.** Creation/occupies/per-asset health are mapped, but **BLOCKER B-1** and **H-2** below; capacity/wear/quality/verification/asset identity still lost. |
| R5 non-integer fail-closed | **Incomplete. BLOCKER B-3**: `waste` and `inventory_override` are not validated (`production_plan.rs:371-386,77-81`), and waste is still rounded into supply (`:129-131`). |
| R6 `temporal_replan` absent-kind failure | **Incomplete. BLOCKER B-4**: the per-run scan filters on presence, but the replan entry `apply_failures` does not. |
| R6 `iccr-plan-check` canonical projection/planning-only | **Holds mechanically** (library projection, `planning_only:true`, `execution_verified:false`, `iccr-plan-check.rs:38`). Error payload omits the flags (`:44`). Because the projection is still unsound, plan-check can print `feasible:true` for an execution-blocked model (probe B-1). |
| R7 already-satisfied target | **Works** (`iccr-user-run.rs:46-70`); caveat: synthetic `termination:"AlreadySatisfied"` reports `executed:true` without any engine run, contradicting the round-2 comment that `executed` requires `CompletedHorizon`. |
| Checkers/docs | `check-iccr3-status.py`, `check-certificate-chain.py` pass; test-matrix counts correct. Minor: `final_target` rejection only checks one exact string; v57 has no freeze membership (only predecessor pins); `CLAIMS.md:32` cites a non-existent test name. |

## BLOCKERs (correctness bugs in claimed fixes)

**B-1 — `graph_from_model` capability over-grant (round 4, new unsoundness).**
`model_graph.rs:77-111` unions every asset's `provides` (all statuses) and every
creation spec's `provides` into one kind-level `EquipmentType.capabilities`.
The canonical engine is per-asset (`engine.rs:1319-1327`: `usable_provider`
requires that specific `Available` asset's `provides` + own health). Probe
`/tmp/iccr3-union-cap.toml`: `lathe-1` Degraded provides `stamp`, `lathe-2`
Available provides `other`.
`iccr-plan-check` → `feasible:true, steps:[stamp]`, exit 0;
`iccr-user-run` → `executed:false, target_met:false, Blocked("capability_missing ...")`,
exit 1. Before round 4 only Available assets' `provides` entered the kind, so
this degraded-asset contribution is new. Same union issue applies to
`spec.provides` at `:109`. The alignment test only covers uniform `provides`,
so it cannot catch this.

**B-2 — `exact_plan` settle accepts one micro-unit shortfall (round 3).**
`exact_plan.rs:54-58`: `state.inventory[index] + 1 >= micro(*need as f64)`.
Fixed-point arithmetic is exact, so the `+1` (1e-6) is an off-by-one
tolerance, not float compensation. Probe: initial inventory `0.999999`, target
`1` → `Optimal { steps: [], cost: 0 }`; recipe output `0.999999` → `Optimal
[almost]`. The “exact / minimum-cost” `Optimal` claim is therefore false at the
boundary (should be `>= micro(need)`).

**B-3 — fractional `waste` bypasses the round-5 fail-closed check.**
`validate_integer_amounts` (`production_plan.rs:371-386`) checks
`initial_inventory` and recipe `inputs`/`outputs` only; `waste` is not checked,
yet `push_step` adds `waste` to `remaining` with `.round()` (`:129-131`).
Probe graph: `a`: → `y`1 (waste `x` 0.6); `b`: `y`1 + `x`1 → `part`1; target
`part` 1 → `Ok([a×1, b×1])`, although `a` yields only 0.6 `x`, so `b` cannot
run. This is the same under-delivery class round 5 claimed to close (the
report says “all recipe flows”). `plan_production_from` also silently drops
non-integer `inventory_override` values (`Planner::new` `:77-81`) instead of
returning `UnsupportedAmount`.

**B-4 — `temporal_replan` still applies a failure that predates the equipment.**
The round-6 presence filter is only inside the per-run scan
(`temporal_replan.rs:98-102`); `apply_failures` at replan entry (`:54-65`)
removes a kind whenever `failure.at_s <= now` and the kind is *currently*
present, regardless of whether it existed at `failure.at_s`. Probe: initial
`press-a`; plan `smelt×2, make-b(creates press-b @20), stamp`; failures
`press-a@25` (real interrupt) and `press-b@15` (before `press-b` exists).
With only `press-a@25`: `completed:true, target_output:1.0, elapsed:35`.
Adding the stale `press-b@15` event: `completed:false, target_output:0.0,
elapsed:25` because the replan deletes the just-created `press-b`. Fix the
filter consistently in `apply_failures`.

## Other concrete remaining risks

- **H-1 (pre-existing, not recorded): `statically_infeasible` is unsound.**
  `capacity_exact.rs:60-67` returns `Infeasible` if *any* recipe has an
  equipment requirement with no producer, even when that recipe is irrelevant
  and another recipe reaches the target. Probe: `direct: ore→part` plus
  `irrelevant: ore→junk` requiring unobtainable equipment; target `part` with
  one ore → `Infeasible`. The audit’s `m5` claim that this is “not a soundness
  bug by itself (BFS still decides)” is wrong: line 72-74 returns before BFS.
  FINDINGS F1/F2 `FIXED` must not be read as `capacity_exact` being sound.
- **H-2 (round 4): kind-level `max min_health` under-approximates and diverges.**
  `model_graph.rs:88-90` takes the maximum `min_health` across all assets of a
  kind; `exact_plan.rs:74-78` and `equipment_available` (`model.rs:160-168`)
  then apply it to every instance, while `available_equipment_kinds`
  (`model_graph.rs:122-135`) uses per-asset health. Probe: `lathe-1` Available
  health .35/min .2, `lathe-2` Degraded health .6/min .5 → kind min .5;
  `available_equipment_kinds={"lathe"}`, `equipment_available("lathe")=false`,
  `exact_plan → Infeasible`, `plan_production_from(override) → Ok([stamp])`,
  `plan_production_from(default)` → `Unreachable`. Calling the max “conservative”
  hides that it yields false Infeasible / path-dependent results.
- **M-1:** `ensure_equipment` never removes `visiting` on `Unreachable`
  (`production_plan.rs:180-211`); snapshots do not restore `visiting`
  (`:146-162`). Repeated failed attempts can turn later valid attempts into
  `Cycle` → `Ok(false)` (incompleteness).
- **M-2:** `capacity_exact` grants (`grants_capabilities`) are still recipe-wide
  and only require *some* positive `equipment_output`; no provider-kind
  binding (`capacity_exact.rs:127-139`).
- **M-3:** `iccr-user-run.rs:84-87` still builds engine `resources` /
  `alternative_pool` from `status == Available` without the health filter used
  for planning; and the AlreadySatisfied shortcut is a behaviour change not
  covered by the round-2 `executed` invariant.
- **M-4:** `exact_plan` `ExactOutcome::Feasible` can never be returned now, so
  `approximation::measure_gap` cannot express partial optimality; for fractional
  graphs the greedy planner returns `UnsupportedAmount` while exact_plan
  succeeds, producing an `exact_outcome:"optimal"` gap with no greedy baseline.

## Documentation accuracy

- **`FINDINGS.md` is stale (item 3 of the review request).** Row **F5**
  (`FINDINGS.md:13`) still says “`iccr-user-run` reports `executed:true` and exit
  0 for Blocked/target-short runs” — that was fixed in round 2 and is now
  false; only the `graph_from_model`/authorization/verification part remains
  open. Row **F6** (`:14`) stops at round 2/3 and does not record the round
  4–6 residuals (B-1, B-3, B-4, H-2). Rows F1/F2 are marked `FIXED` without
  noting H-1/M-2. **F11–F14 exist only as an appended table-less block**
  (`:33-36`) after the prose, while `NON-CLAIMS.md:17` still lists open
  findings as only `F4–F6, F8–F10` (omits F11–F14).
- **`round8/REPORT.md` is accurate**: baseline/revert claims check out (only
  audit docs in `e4ced379..108a7c45`), E1 remains open, no test-count change,
  counts verified against the tree.
- **`CLAIMS.md`**: says round 2 added
  `single_command_user_runner_rejects_fractional_target_shortfall`; the actual
  test is `single_command_user_runner_rejects_non_integer_planner_quantity`
  (`tests/model_cli.rs:323`). `CLAIMS.md`/round4 report also overstate health
  fidelity given H-2, and the checker report “17 versions … freeze membership”
  when only v41–v56 have freeze files (v57 is predecessor-pinned only).

## Verification actually run

- `cargo test -p poie-iccr --lib -- offline ... capacity_exact exact_plan
  production_plan temporal_replan` → 26 passed.
- `cargo test -p poie-iccr --test model_cli --test model_graph_alignment` → 8 + 1
  passed.
- `check-iccr3-status.py`, `check-iccr2-status.py`, `check-certificate-chain.py`,
  `check-claims.py` → pass.
- Probes B-1…B-4, H-1, H-2 and the authorization-creation probe reproduced the
  outputs quoted above against `target/debug`.
