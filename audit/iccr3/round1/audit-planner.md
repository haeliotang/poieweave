# ICCR-III Gate 0 — Planner / Executor / Expansion Shared-Semantics Audit (Round 1)

- Task: `task-3` (planner/executor/expansion semantics).
- Baseline audited: `main` `e842b4a9447acfa1965de57f61ccb9b42b8f931f` (ICCR-II merge #937), reading the checkout at `/Users/hao/Documents/poieweave`.
- Auditor: `planner-auditor`.
- Mode: read-only. Only this report file was written by this auditor. Reproductions used ephemeral files under `/tmp/iccr3-*` and the already-built `target/debug` binaries / rlibs; no implementation or existing audit file was modified.

> **Baseline integrity note (must be resolved by the lead).** The worktree was clean when this audit started. While the audit was running, an uncommitted 64-line change appeared in `crates/poie-iccr/src/capacity_exact.rs` (mtime 15:24:37; rlib rebuilt 15:25:11). The change adds a `best_energy` map and an `equipment_output` guard, i.e. it fixes two of the defects reported below as B5, and adds two regression tests. This was not made by me. By the end of the round the worktree also showed uncommitted edits in `audit/iccr2/{DECLARATION.md,FINAL-AUDIT.md,REPORT.md,STATUS.json}`, `scripts/check-iccr2-status.py`, and a new `audit/iccr2/phase113/SUPERSEDED.md`; none were made by this auditor. All findings below are pinned to `e842b4a9` (`git show e842b4a9:crates/poie-iccr/src/capacity_exact.rs`), and B5 is specifically the **baseline** behaviour before that uncommitted patch. The dirty tree violates the pre-registered "repository state verified before any ICCR-III edit" / clean-baseline requirement and must not be counted as a clean audit baseline until the patch is either reverted or handled as an explicit successor change.

## Verdict

**BLOCKED / FAIL for Gate 0 planner–executor–expansion shared semantics.** The planner, the canonical executor, the exact planners, the temporal loop and the expansion evaluator do not operate on one state contract. In the actual user-facing path (`iccr-plan-check` / `iccr-user-run`), plans are produced from a lossy `Hypergraph` projection of the canonical `Model`, then accepted/reported before any execution, and canonical execution can block or finish without ever reaching the requested target while the runner says `"executed": true` and exits 0.

Blocking findings first:

| ID | Severity | Finding |
| --- | --- | --- |
| B1 | BLOCKER | `model_graph::graph_from_model` drops health/wear/creation/commissioning/authorization/occupancy/capacity/verification and turns every `Available` asset into verified health-1 equipment; planner and canonical executor therefore operate on different state contracts. Reproduced: plan `feasible:true` → execution `Blocked` / `IncompleteAtHorizon` / target unmet. |
| B2 | BLOCKER | `iccr-user-run` reports `"executed": true` and exit 0 for `Blocked` and `IncompleteAtHorizon` outcomes and never checks the target stock; `iccr-plan-check` reports `feasible: true` with no execution at all. Reproduced with a plan whose target is 1 and actual final inventory is 0.6, and with `Blocked` runs. |
| B3 | BLOCKER | `production_plan` is unsound: unverified equipment grants capability; a failed producer attempt leaks consumed inputs and produces `Unreachable` on a feasible graph (order-dependent); `max_steps` is bypassed by repeated runs of the same recipe. All three reproduced. |
| B4 | BLOCKER | `exact_plan` ignores `requires_equipment` entirely and ignores `health`; it returns `Optimal` with no press when a recipe requires equipment. Capability acquisition is declaration-order dependent (same graph reordered is `Infeasible`). Reproduced. |
| B5 | BLOCKER (baseline) | At `e842b4a9`, `solve_capacity_exact` prunes a lower-energy path to the same physical state because its visited key omits energy → false `Infeasible` depending on recipe order; it also grants a recipe's `grants_capabilities` when any pre-existing equipment exists, with no equipment output. Both reproduced. (An uncommitted worktree patch after this audit began addresses both; see integrity note.) |
| B6 | BLOCKER | Expansion "gained" is only structural reachability, not executability: `graph::solve` explicitly is not a schedule. Proposal fields `construction.duration_s`, `construction.energy`, `construction.goals`, `upkeep_*`, `external_inputs`, `failure_modes` are never used by `structural_gain`/`temporal_gain`; the phase-23 helper builds a proposal with none of them and bypasses `load()` validation. Engine ignores verification levels, so "gained only after commissioning" is not enforced at execution. |
| B7 | BLOCKER | Authorization contracts diverge: planner `PlanningAuthorization` bypasses `allowed_equipment_kinds` through initial equipment, reports `Unreachable` instead of `Unauthorized` for capability-only routes, has no time/asset semantics; model `capability_authorizations` are ignored by planner and `iccr-user-run`; canonical engine enforces them → plan feasible/executed true but canonical `Blocked`. Reproduced. |
| B8 | MAJOR | `temporal_replan` is a parallel toy executor: no precondition/capability/equipment checks at execution, no energy/waste/wear/count, fractional plan arithmetic differs from execution (`plan Ok` → `completed:false`), and a failure event for an equipment kind that is not present still interrupts a run. Phase 97 itself disclaims canonical-engine integration. |
| B9 | MAJOR | `poie-plan::plan` does not carry material state between goals: one stock unit can be allocated to two goals, both reported `goals_met`, with no inventory revalidation; SAP/property tests only check structure. Reproduced. |
| M1 | MAJOR | `poie-whatif`/desktop promotion treats static `"planned"` as promotable to proposed actions; only structural SAP checks follow; nothing executes the plan or checks material feasibility. |
| M2 | MAJOR | `poie-iccr::expansion::net_expansion` verdict ignores `maintenance_delta` and `consumed_delta`, sums heterogeneous resources into one scalar, and starts the expanded arm with free initial equipment; its own positive test relies on a free extra press. |
| M3 | MAJOR | `expansion_integration::model_from_graph` formats every flow as `"item"` while declaring `electric-energy` in `J`, so energy graphs cannot round-trip; `net_expansion`/`native_expansion`/proposal evaluators are disconnected from each other. |
| M4 | MAJOR | The named bridge test `iccr_model_can_be_planned_by_poie_plan` is vacuous; several other plan/expansion tests assert planner acceptance, structural classification, or `CompletedHorizon` rather than target achievement. Details in the evidence section. |
| m1 | MINOR | `iccr-plan-check` duplicates `model_graph::graph_from_model` instead of calling it (drift risk); `production_plan`'s `SearchLimit`/limit semantics are mis-documented for repeated runs. |

## Contract map (what each layer actually models)

| Constraint | `production_plan` (`production_plan.rs`) | `exact_plan` (`exact_plan.rs`) | `capacity_exact` (`capacity_exact.rs`) | Canonical engine (`poie-viability/src/engine.rs`) | `reproduction.rs` | Expansion `structural_gain` (`poie-expansion`) |
| --- | --- | --- | --- | --- | --- | --- |
| Asset status/health | initial via `equipment_available`; override bypasses health; created equipment always healthy | only `verified`; no health | no health/status concept | `usable_provider` checks status + `asset_health` (`:1319-1327`); wear `:1395-1435` | checks verified + `health >= min_health` (`:50-62`) | status/`requires`; process verification and capability level only |
| `wear_per_use` | ignored | ignored | ignored | enforced per completed step | enforced (`apply_recipe`) | ignored |
| `verified_on_completion` / `count` | ignored; kind/capability granted unconditionally (`:116-121`) | verification checked, count not (`:105-111`) | explicit `equipment_output` only, count added | `create_assets_for_step` honours both (`:1441-1478`) | honours both (`:92-104`) | not modelled |
| `requires_equipment` | enforced, but authorization bypass | **not checked at all** | explicit `equipment_requirement` | no direct field (only `occupies`/provider checks) | enforced (`:77-81`) | not modelled |
| `duration` / horizon | ignored | ignored | summed, never constrained | tasks/scheduler durations/horizon | ignored | ignored (duration_s loaded only) |
| `energy_j` / `electric-energy` | `energy_j` ignored; energy treated as ordinary resource | ignored | cumulative budget only | input debited; **output `electric-energy` debited too** (`:1725-1733`) | ignored | ignored (proposal `construction.energy` unused) |
| Process verification / capability verification | not checked (`graph_from_model` sets verified=true) | process verification not checked; capability level not modelled | not modelled | **not checked** (`usable_provider` ignores `capability_verification`; no `process.verification` check) | not modelled | checked at `min_verification` |
| Authorization | separate static allowlist (bypassable, no time/asset) | none | none | `capability_authorizations` + identity tokens (`:1329-1336`) | none | none |
| Occupies / capacity / quality | dropped by `graph_from_model` | ignored | only equipment counts | checked in `enforce_step_capabilities` (`:1358-1388`) | ignored | only structural `occupies`/degraded |
| Material rounding | inputs `ceil`, outputs `round`/`ceil` (`:221`, `:113-115`, `:259-266`) | f64 balances | u32 | exact f64 (`:1626-1666`) | f64 | f64 SI |

The canonical ontology contract itself says the structural solver "is not a schedule": `crates/poie-ontology/src/graph.rs:10-11` — "Time, capacity and concurrency are not checked in v0.1, so a `candidate` is not a schedule"; the renderer repeats it at `:1012`. Gate 0's contract (`docs/iccr2/UNIFIED-SEMANTICS.md:9-18`) says the canonical `Model` + checkpoint/outcome is the single authoritative state and `Hypergraph` must be only a compiled input, not a second live state. The planners and `temporal_replan` still hold live inventory/equipment state in their own projections.

## BLOCKER findings

### B1 — `graph_from_model` is a lossy projection; "feasible" plans are not executably reachable

Evidence:

- `crates/poie-iccr/src/model_graph.rs:23-46` builds each `Recipe` from `Process` but sets `outputs_equipment: Vec::new()` (`:38`), `requires_equipment: Vec::new()` (`:40`), `energy_j: 0.0` (`:42`), `waste: Vec::new()` (`:43`), `verified: true` (`:44`). It therefore drops `process.creates_assets`, `commissions`, `occupies`, `capacity_required`, `accepted_qualities`, `restores`, `process_yield`, and all wear/repair/scrap behaviour.
- `model_graph.rs:49-68` maps every `AssetStatus::Available` asset to `EquipmentInstance { health: 1.0, verified: true }` (`:62-67`), builds `EquipmentType` with `wear_per_use: 0.0` (`:53-59`) and takes `asset.provides` without consulting `capability_verification`, `asset_health`, or `degraded`. `available_equipment_kinds` (`:79-86`) filters only on `status == Available`.
- The canonical executor does enforce the omitted state: `usable_provider` (`crates/poie-viability/src/engine.rs:1319-1327`) requires `Available` + `health >= min_health`; `apply_step_wear` (`:1395-1435`) decrements health and can move an asset to `Degraded`/`Failed`; `enforce_step_capabilities` (`:1338-1388`) checks authorization, `occupies` capacity and quality; `create_assets_for_step` (`:1441-1478`) respects `verified_on_completion`/`count`.
- `crates/poie-iccr/src/bin/iccr-user-run.rs:26-34` plans exclusively on `graph_from_model(&model)` and `available_equipment_kinds(&model)`; `:83` executes that plan on the original `model`. `iccr-plan-check.rs:16-84` independently repeats the same lossy conversion.

Reproductions (all run from `/Users/hao/Documents/poieweave` against the built `target/debug/iccr-*` binaries):

1. **Wear** — `/tmp/iccr3-wear-model.toml`: asset `machine-1` provides `make`, health 1.0 / min 0.2; `[[process_wear]] process="grind" per_use=0.5`; `grind` (ore→steel, requires `make`); `assemble` consumes 3 steel and outputs 1 part. Planner sees no wear and says:
   - `iccr-plan-check`: `{"feasible": true, "steps":[{"recipe":"grind","runs":3},{"recipe":"assemble","runs":1}]}`
   - `iccr-user-run part`: `feasible:true`, `executed:true`, `termination: Blocked("capability_missing: process grind requires \"make\" with no healthy Available authorized provider")`, `final_inventory: {"ore":8.0,"steel":2.0}`, exit 0. The target `part` is absent.
2. **Time/horizon** — `/tmp/iccr3-time-model.toml`: `grind` duration 4000 s ×2 plus `assemble` 10 s; runner fixes `horizon_s: 3600` (`iccr-user-run.rs:73-82`) while the planner receives no duration/horizon. Output: `feasible:true`, `executed:true`, `termination: IncompleteAtHorizon("initial repair")`, `final_inventory: {"ore":5.0}`, exit 0.
3. **Energy** — `/tmp/iccr3-energy-model.toml`: `generate` (ore→10 J electric-energy), `smelt` (5 J→steel). Planner treats energy output as supply and returns `[generate, smelt]`, `feasible:true`; canonical execution: `executed:true`, `termination: Blocked("insufficient electric-energy at step completion")`, final `{"ore":1.0}`, exit 0. Canonical engine debits `electric-energy` in its **output** loop as well as its input loop (`engine.rs:1644-1652`, `:1725-1733`); this is also a cross-audit flag for the engine auditor, but the planner/executor mismatch stands regardless.
4. **Authorization** — `/tmp/iccr3-auth-model.toml`: asset `press-1` provides `stamp` (`verified`), but the model has a `capability_authorizations` entry only for capability `other`. Planner ignores authorizations and says `feasible:true`; canonical execution: `executed:true`, `termination: Blocked("capability_missing: process stamp requires \"stamp\" with no healthy Available authorized provider")`, exit 0.
5. **Verification level** — `/tmp/iccr3-modeled-model.toml`: asset `press-1` status `available` with `capability_verification = { "stamp" = "modeled" }`, process `stamp` verification `modeled`. `iccr-user-run` reports `executed:true`, `termination: CompletedHorizon`, `part:1.0`. Yet `graph::solve` at `Demonstrated` would block this route (`graph.rs:582-588` for process verification, `:645-659` for capability verification). The canonical engine ignores both verification levels (`usable_provider` only checks status/health; `process.verification` is not read in `engine.rs`), so an expansion "Built" stage (added asset `Available`, capability `modeled`, process `modeled`) is executable even though `structural_gain` claims it is not a `Candidate` at the operating threshold. This directly undermines the commissioning-only expansion claim.

### B2 — Planner acceptance is reported as execution success; no postcondition check

Evidence:

- `crates/poie-iccr/src/bin/iccr-user-run.rs:83-99`: on `Ok(native)` the binary unconditionally prints `"executed": true` and exits 0. It does not inspect `native.outcome.termination` (even though `Blocked(...)` / `IncompleteAtHorizon(...)` are returned as `Ok`), does not compare `native.outcome.final_inventory` to the requested `target` (target is used only for planning at `:30`), and does not verify `created`/lineage. The only error path is an `Err` from the engine call (`:100-109`). It prints `"feasible": true` on the same output even when execution is blocked.
- `crates/poie-iccr/src/bin/iccr-plan-check.rs:107-123`: on successful planning it prints `"feasible": true` and exits 0. It never invokes any executor and never re-checks the plan against the canonical `Model`; a plan built from `Process.inputs/outputs` only can be accepted while canonical execution blocks on `occupies`, verification, health, authorization or quality.
- Tests only cover the happy path: `crates/poie-iccr/tests/model_cli.rs:130-279` (`user_model_end_to_end_planning_and_execution`, `single_command_user_runner_plans_and_executes`) asserts `executed == true`, `CompletedHorizon`, and steel 1 for a model with a healthy verified asset, integer quantities, no wear, no authorization. There is no test where execution is blocked or target is short.

Additional reproduction (fractional target shortfall, `CompletedHorizon`):

- `/tmp/iccr3-frac-model.toml`: `smelt` consumes 1 ore and outputs `0.6 item` steel; target `steel` is 1. `iccr-plan-check` returns `feasible:true`, `[smelt ×1]` because `production_plan` computes `output_amount = ceil(0.6) = 1` (`production_plan.rs:259-266`) and adds `round(0.6) = 1` to its ledger (`:113-115`). `iccr-user-run` returns `executed:true`, `termination: CompletedHorizon`, `final_inventory: {"ore":1.0,"steel":0.6}`, exit 0. The requested target (1) was never reached, yet both the plan and the runner report success.

Impact: Gate 8's "single-command user network runner" and Gate 3's "plan-to-canonical native execution" are not actually verified by this interface; a downstream consumer that trusts `feasible`/`executed`/exit code gets false acceptance. At minimum, `executed` must require `termination == CompletedHorizon` **and** the target inventory predicate; `feasible` must not be printed as a success claim for an unexecuted canonical model.

### B3 — `production_plan` is unsound in three independent ways

Code: `crates/poie-iccr/src/production_plan.rs`.

1. **Unverified equipment grants capability.** `push_step` (`:116-121`) always inserts `output.kind` into `self.equipment` and extends `self.capabilities` from its `EquipmentType`, ignoring `AssetOutput.verified_on_completion` and `AssetOutput.count`. It never increments/decrements equipment count and never applies `wear_per_use`. In the canonical engine an unverified creation is `AssetStatus::Unknown` and registers no provider until a commissioning step (`engine.rs:1448-1466`); `reproduction.rs:92-104` likewise respects both fields; `exact_plan.rs:250-261` explicitly asserts unverified creation alone is `Infeasible`. Reproduced with `/tmp/iccr3_repro.rs` case A: graph `make-press` (steel→[], `outputs_equipment: press count1 verified_on_completion:false`), `stamp` (steel→part, requires capability `stamp`), initial steel 2. `plan_production` returns `Ok([make-press×1, stamp×1])`; `run_cycles` on the same graph ends with inventory `{"steel":0.0}` (no part); `exact_plan` says `Infeasible`.
2. **Failed producer attempts leak state and cause false `Unreachable` (declaration-order dependent).** `ensure_recipe` (`:217-229`) consumes inputs through `ensure_resource` and only returns `Ok(false)` when an input fails; it does not snapshot/roll back `inventory`, `remaining`, or already-pushed steps. `ensure_resource` (`:256-289`) then tries the next producer on the mutated state. Reproduced (`/tmp/iccr3_repro_backtrack.rs`, case H): resources `a,b,x`; recipes `p1: a+b→x` then `p2: a→x`; initial `a=1`. `plan_production` returns `Err(Unreachable("x"))` even though `p2` alone is feasible; with `p2` declared first it returns `Ok([p2])`.
3. **`max_steps` is bypassed by repeated recipe runs.** `push_step` (`:104-112`) checks `self.steps.len() >= self.limit` and then merges a run into an existing step, which does not increase `steps.len()`. Reproduced (same harness, case I): target `part` via `assemble` needing 3 steel and `grind` ore→steel; `plan_production(..., max_steps=2)` returns `Ok([grind runs=3, assemble runs=1])` — four firings under a limit of two. The unit test `step_limit_is_not_infeasibility` (`:416-429`) only uses distinct recipes and never catches this. Note this also interacts with the "SearchLimit is never infeasibility" doc (`:7-8`): repeated runs can silently exceed the caller's step budget instead of returning `SearchLimit`.
4. (Related arithmetic, see B2.) `ensure_recipe` uses `input.amount.ceil()` (`:221`) while the canonical executor consumes exact f64 (`engine.rs:1626-1666`); `push_step` rounds outputs (`:114`). Any fractional model is planned in a different numeric currency than it is executed.

### B4 — `exact_plan` ignores `requires_equipment` and health; capability/order dependence

Code: `crates/poie-iccr/src/exact_plan.rs`.

- The search's only gate is `recipe.requires_capabilities.is_subset(capabilities)` (`:83-85`); `recipe.requires_equipment` is never read anywhere in the file. `equipment` is not part of state at all. Reproduced (`/tmp/iccr3_repro.rs`, case B): a recipe `smelt` with `requires_equipment: ["press"]`, `equipment_types` containing a press, `equipment: []` and no `requires_capabilities` returns `Optimal { steps: [smelt×1], cost: 1 }`. `reproduction::can_apply` (`reproduction.rs:77-81`) and canonical engine `enforce_step_capabilities` would reject the step without a press.
- Initial capabilities are built from `instance.verified` only (`:140-147`), ignoring `instance.health >= kind.min_health` (contrast `model.rs:149-158` and `reproduction.rs:50-62`). A failed/degraded-health press is treated as fully capable.
- Search order is the declaration order of `graph.recipes`: a capability produced by a later-declared recipe is unavailable to an earlier-declared consumer, so the same problem can be `Infeasible` or `Optimal` after reordering. Reproduced (`/tmp/iccr3_repro_exact_order.rs`): `[stamp, make-press]` → `Infeasible`; `[make-press, stamp]` → `Optimal { make-press×1, stamp×1, cost:2 }`.
- `verified_on_completion` checking (`:105-111`) does not check `count`; a zero-count output still extends capabilities. Energy, duration, wear are absent.
- Existing tests (`exact_plan.rs:157-263`, `tests/exact_oracle.rs`, `tests/exact_boundary.rs`) use no `requires_equipment`, no health and no fractional quantities, so none of these defects are covered.

### B5 — `capacity_exact` (at `e842b4a9`): false `Infeasible` from energy pruning and capability from nowhere

The following is against the committed baseline file; note the uncommitted worktree change described at the top already replaces the `visited` set with `best_energy` and changes the capability condition.

- **Energy is not part of the visited state.** `StateKey` is `(inventory, equipment, capabilities)` (`capacity_exact.rs:44`); BFS pushes `(key, next_energy, ...)` (`:129-132`) but records only `visited.insert(key)`. A higher-energy path reaching a state first suppresses a lower-energy path to the same state. `energy_budget` is checked only along the current path (`:102-107`), so continuation from the higher-energy prefix can be over budget while the pruned lower-energy path was feasible. Reproduced (`/tmp/iccr3_repro_c.rs`): resources `ore, token, part`; recipes `prep1` (ore→token, 100 J), `prep0` (ore→token, 0 J), `make` (token→part, 5 J); initial ore 1; target part 1; `energy_budget: Some(100.0)`. With order `[prep1, prep0, make]` → `Infeasible`; with `[prep0, prep1, make]` → `Optimal { steps: ["prep0","make"], energy_j: 5.0 }`. `Infeasible` here is not "exhausted reachable states" as `phase103/REPORT.md:8-9` claims; a feasible state was pruned.
- **Capability granted without equipment output.** `:123-126` grants `recipe.grants_capabilities` whenever `next_equipment.values().any(|amount| *amount > 0)`; this is true whenever **any** equipment exists, including initial equipment, even if the fired recipe has no `equipment_output` at all. Reproduced (`/tmp/iccr3_repro.rs`, case D): initial equipment `base:1`, recipe `free-cap` has no equipment output but `grants_capabilities:["stamp"]`, recipe `make-part` requires `stamp`; solver returns `Optimal { steps:["free-cap","make-part"] }` although nothing provides `stamp`. The capability is also never tied to a provider identity or quantity (`grants_capabilities` is recipe-wide, not per equipment kind).
- Existing tests (`capacity_exact.rs:156-212`) only use one recipe order, equipment output that provides the capability, and no initially-present equipment + empty-output grant, so neither bug is covered. `phase103/CLAIMS.json` `capacity_energy_coupled_exact_planning_baseline: VERIFIED (SCOPED SMALL)` is unsound for the stated `Infeasible`/energy semantics at this baseline.

### B6 — Expansion claims: structural "gain" is not executable; declared costs and failure modes are not evaluated

**B6a — `structural_gain` is reachability, not execution.**
`poie-expansion/src/structural.rs:91-143` only calls `graph::solve` on `proposal.stage_model(base, stage)` for each stage. `graph::solve` is explicitly "not a schedule" (`poie-ontology/src/graph.rs:10-11`, `:1012`): time, capacity, concurrency, inventory over time and energy budgets are not checked. `Stage::Commissioned` is explicitly "A hypothesis: the claim holds only if commissioning reaches that level" (`proposal.rs:145-147`), and `phase23/REPORT.md:8-11` only claims structural `obtain:part` gained for the one proposal at `Modeled` threshold. Nothing executes the commissioned plan or checks horizon/energy/capacity. Our B1 reproduction 5 additionally shows the canonical engine does not enforce verification levels: a `Built`-stage asset (`Available`, capability `modeled`) with a `modeled` process executes to `CompletedHorizon` even though `structural_gain` at `Demonstrated` would not call it a candidate. Thus "gained only after commissioning" is a structural-layer statement, not an execution guarantee.

**B6b — Proposal fields loaded but never evaluated.**
`poie-expansion/src/proposal.rs:293-309` loads `construction.duration_s` (`:294`), `construction.energy` (`:296`), `construction.goals` (`:298`), `upkeep_resources` (`:304`), `upkeep_processes` (`:305`), `external_inputs` (`:306`), `failure_modes` (`:309`). The only consumers are:
- `construction_draw` (`:341-365`): only `construction.resources` + `bootstrap_resources` (merged by max);
- `stage_model` (`:377-432`): resource draw, `construction.assets`/`bootstrap_assets` marked `Failed`, added assets/processes/lots;
- `failure_modes`: only validated in `load()` (`:252-282`) and read by a test (`tests/vec_accounting.rs:257-260`). No code in `structural.rs`, `temporal.rs`, `poie-viability`, or the planners consumes `upkeep_resources`, `upkeep_processes`, `external_inputs`, `construction.energy`, `construction.goals`, `duration_s` or `failure_modes` for evaluation.
- `expansion_integration::stamping_expansion_proposal` (`expansion_integration.rs:155-213`) is built by struct literal and sets `construction.energy: None` (`:198`), `upkeep_resources: vec![]` (`:206`), `upkeep_processes: vec![]` (`:207`), `external_inputs: vec![]` (`:208`), `bootstrap_assets: vec![]` (`:209`), `bootstrap_resources: vec![]` (`:210`), `failure_modes: vec![]` (`:211`). It declares an added asset `press-expansion-1` without a failure mechanism; `ExpansionProposal::load` would reject that (`proposal.rs:275-282`), but the struct-literal path bypasses validation and `structural_gain` never re-checks. So the phase-23 "shared semantics" evidence deliberately has zero upkeep/external dependencies/failure modes, and construction has no asset occupancy or energy.
- `poie-expansion/src/lib.rs:12-16` claims temporal comparison uses a "common exogenous source" and that the expanded branch carries the added assets' failure mechanisms. `poie-expansion/src/temporal.rs:34-83` takes two arbitrary `&[RunTrace]` and a caller-chosen `TimeWindow`; it never sees the proposal, never adds failure modes, and never enforces a common source. Its own property test (`tests/expansion_properties.rs:160-260`) generates independent random base and expanded traces and even passes the same trace for both sides in `tests/vec_accounting.rs:211-222`.
- `evaluate_stamping_expansion` (`expansion_integration.rs:215-221`) evaluates at `Verification::Modeled`; the test `iccr_graph_evaluates_through_expansion_structural_gain` (`:304-312`) checks only that `gain.gained` contains `obtain:part` and stage labels contain `commissioned`; it does not assert the `Built` stage is blocked, nor any execution/upkeep/failure outcome.

**B6c — `net_expansion` is a separate, weaker accounting path.**
`poie-iccr/src/expansion.rs:107-152`: `maintenance_delta` (`:125`) and `consumed_delta` (`:123-124`) are computed and reported but never used in the verdict (`:127-139` only checks capability-cycle delta, lost capabilities, `service_cycles`, and scalar `inventory_delta`). `inventory_delta` sums all resource quantities regardless of unit (`:122`, `total_inventory_from` `:154-156`), so kg + item + J are added. `measure` starts both arms from `initial_state(graph)` (`:65-68`), so extra initial equipment/inventory in the expanded graph is free; the in-repo test `redundant_press_can_be_positive_when_total_inventory_is_preserved` (`:258-278`) directly adds a full-health press `p2` to the expanded graph and asserts `Positive` with no construction/wear/energy cost. `net_expansion` has no callers outside `expansion.rs` tests (grep across `crates`), so it is not evidence for an integrated Gate 4 accounting path.

**B6d — `native_expansion` (Gate 4 actual path) has its own omissions.**
`crates/poie-viability/src/native_expansion.rs:45-117`: `compare_native_expansion` judges `Positive` on `output_delta > 0`, `consumption_delta <= 1e-9`, `energy_delta <= 1e-9`; `repair_events`/`scrap_events` are measured but not used in the verdict (`:95-105`); `consumption_delta` sums resource quantities across units (`:90`); `summarize_native_run` derives `consumed` only as `(initial - final).max(0)` (`:49-61`), netting intermediate consumption. Phase 12/29/78/89 explicitly scope their claims to single scenarios; they do not substitute for the missing proposal-level cost/failure evaluation above.

### B7 — Authorization boundaries are inconsistent across planner, runner and engine

- `PlanningAuthorization` (`production_plan.rs:29-33`) contains only `allowed_capabilities` and `allowed_equipment_kinds`; it has no time validity, asset/kind binding beyond equipment kind, or mandate semantics, unlike canonical `capability_authorizations` (`model.rs:271-280`; `engine.rs:1329-1336`).
- `Planner::new` (`:74-88`) adds all initial available equipment to `self.equipment` and derives capabilities from it without checking `allowed_equipment_kinds`. `ensure_capability` (`:158-180`) checks `allowed_capabilities`, then returns early if the capability is already in `self.capabilities` — so an initially present equipment kind outside the allowlist still grants an allowed capability. Reproduced (`/tmp/iccr3_repro_auth.rs`, case F1): allowed capabilities `{stamp}`, allowed equipment kinds `{}`, initial verified press providing `stamp`, recipe only `requires_capabilities:["stamp"]` → `Ok([stamp])`. The phase-31 test that expects `Unauthorized` only covers a recipe that also lists `requires_equipment:["press"]` (`production_plan.rs:578-586`), so it does not catch this.
- `ensure_capability` line `:175` uses `self.ensure_equipment(&kind).is_ok()`, swallowing `PlanError::Unauthorized` (and `SearchLimit`) from the equipment producer path; it then returns `Unreachable("capability:...")`. Reproduced (case F2): no initial equipment, capability-only recipe, unauthorized equipment producer → `Err(Unreachable("part"))`, not `Unauthorized`. This contradicts phase-31's "out of boundary explicit `Unauthorized`" claim (`phase31/REPORT.md:9-11`, `CLAIMS.json:5-7`).
- `plan_production_authorized` is only called by its own unit tests (grep: definition + tests in `production_plan.rs`); `iccr-plan-check`, `iccr-user-run`, `plan_production_from`, and `temporal_replan` all pass `authorization: None`. `graph_from_model` never reads `model.capability_authorizations`; `iccr-user-run` passes no authorization to the engine. Reproduction 4 above: model authorizes only `other`; planner says `feasible:true`; canonical engine returns `Blocked(capability_missing ... authorized provider)`; runner still says `executed:true`, exit 0. Gate 3's "all plans remain within human-preset authorization boundaries" (`phase113/ACCEPTANCE.json:211-217`) is therefore unsupported; phase 31 itself lists `authorization_boundary_completeness: NOT ESTABLISHED`.

### B8 — `temporal_replan` executes a plan on a second, weaker state machine

Code: `crates/poie-iccr/src/temporal_replan.rs`.

- State is `BTreeSet<String>` of equipment **kinds** (`:37-39`), no counts/health/verification; `initial_equipment` is a caller-provided kind set (`:32`).
- Planned steps are applied directly at `:106-116`: inputs subtracted and outputs added with f64 arithmetic, `verified_on_completion` equipment inserted by kind, `count` ignored; `requires_capabilities`/`requires_equipment` are never re-checked at execution, `energy_j` and `waste` ignored, no wear applied (`apply_recipe` in `reproduction.rs:84-114` at least enforces wear/count; this does not).
- Failure handling (`:96-105`) selects the first failure in `(now, now+run_duration]` regardless of whether the failed kind is in current equipment or used by the step; `equipment.remove` return value is ignored (`:101`), yet `interruptions += 1`, `interrupted = true`. Reproduced (`/tmp/iccr3_repro_auth.rs`, case G): simple `smelt` ore→part, no equipment, one failure event `{at_s:0.5, kind:"not-in-graph"}`, `replan=false` → `TemporalOutcome { completed:false, target_output:0.0, elapsed_s:0.5, interruptions:1 }`. An unrelated/nonexistent equipment failure interrupts a run.
- Plan/execution arithmetic mismatch: `plan_production_from` uses integer rounding; timeline uses f64. Reproduced (`/tmp/iccr3_repro.rs`, case E): `smelt` outputs `0.6 part`; `plan_production` returns `Ok([smelt×1])`; `run_temporal_plan` returns `completed:false, target_output:0.6, elapsed_s:1.0`. The plan was accepted, the "execution" did not reach target.
- Phase 97 honestly states `canonical_engine_continuous_time_replanning: NOT ESTABLISHED` (`audit/iccr2/phase97/REPORT.md:14-15`, `CLAIMS.json:7-9`), so this component's claim is scoped to a planning model. However, `phase113/ACCEPTANCE.json` cites phase 97 for Gate 3 "task graph expands dynamically..." (`:180-188`) and "autonomous replanning after failure..." (`:190-198`) and Gate 2 "capability change triggers ... dynamic replanning" (`:124-131`) without keeping the "not canonical" qualifier. The unit tests use `wear_per_use: 0.0`, `energy_j: 0.0`, integer outputs (`temporal_replan.rs:168-193`), so they do not cover any of the above.

## MAJOR findings

### B9 — `poie-plan::plan` allocates the same stock to multiple goals; state is only partially patched

- `crates/poie-plan/src/plan.rs:125` clones the model into `working`; each goal calls `graph::solve(&working, &query)` (`:146`). After a goal the only mutation is `restore_patch.asset_status` for `step.restores` (`:200-211`; same at `:295-299`). No lot quantity is deducted for `step.allocations`, no health/wear is applied, and an un-restored route is not reflected.
- Reproduced (`/tmp/iccr3-dual-goal.toml` + `/tmp/iccr3_repro_plan.rs`): model with one accepted `sleeve`, `pump-a` and `pump-b` both `failed`, `fix-a`/`fix-b` each consuming 1 sleeve and restoring its pump. Request with goals `Restore(pump-a)` (priority 10) and `Restore(pump-b)` (priority 9) returns `goals_met: ["restore:pump-a","restore:pump-b"]`, `goals_unmet: []`, and both actions allocate `("sleeve", 1.0)` — two sleeves consumed from one available unit. A canonical execution would block the second action.
- `plan_properties.rs:110-205` drives multi-goal randomised instances but only asserts ordering, uniqueness, determinism, goal-partition, SAP validation and horizon; it never checks material feasibility or executes the plan. `sap::validate_plan_through_sap` (`sap.rs:147-211`) checks overlap/order and per-action dispatch fields, not cumulative stock.
- This is also a Gate 0 state-contract violation: the planner's `working` model is not the true post-action state unless the caller externally re-patches it after every action, and the API does not require or verify that.

### M1 — what-if "planned" results can be promoted without execution

- `poie-whatif/src/lib.rs:422-506` (`run_plan`) runs only `poie_plan::plan`, maps `goals_unmet.is_empty()` to `"planned"` (`:509-521`); it does not execute. `OutcomeKind.caveat` (`:533-536`) says it is a static snapshot, not a physical feasibility proof.
- `apps/desktop/src-tauri/src/whatif.rs:572-575` permits `whatif_promote_propose` when `mode == "plan"`, `outcome.plan == Some("planned")`, and actions are non-empty; the only further validation is `preview_actions` (SAP structural checks, `:586-596`). Neither execution nor cumulative material feasibility is checked. Combined with B9/B1, a "planned" static result can yield proposed actions that canonical execution will block. The module explicitly creates no Authorization/dispatch, so this is a promotion-readiness issue rather than a direct dispatch bug.

### M2 / M3 — expansion accounting / integration gaps

- `poie-iccr/src/expansion.rs:107-152`: verdict ignores `maintenance_delta`/`consumed_delta`; `total_inventory_from` sums unitful resources; free initial equipment in expanded arm; own positive test (`:258-278`) relies on it.
- `poie-iccr/src/expansion_integration.rs:20-147`: `model_from_graph` declares `electric-energy` unit `"J"` (`:26`) but formats every process input/output as `"{} item"` (`:89-92`, `:110-113`), so any graph with energy fails model dimension validation; it also discards `instance.health`/`min_health` (sets `AssetStatus::Available` for all verified instances) and sets every capability to `Verified`, so a staged `Built` expansion cannot be round-tripped to a model that represents `modeled` capabilities. `model_from_graph` is only exercised by the energy-free `graph()` in `expansion_integration.rs:237-312`.
- `poie-iccr/src/expansion_value.rs` and `expansion_future.rs` are standalone formulas with caller-supplied rates; `external` prices in `value_expansion_with_prices` are not connected to `ExpansionProposal.external_inputs`, and `FuturePotential.maintenance_per_cycle` is not connected to asset wear/upkeep. Phase 54/55/73 scope these as exogenous valuation models; they are not evidence for an integrated costed expansion path.
- `phase12`/`phase29`/`phase78`/`phase89` native-expansion tests show scoped positive/zero/negative cases and a construction-loss snapshot, but the evaluator they use (`native_expansion.rs`) still does not use `repair_events`/`scrap_events` in the verdict and sums heterogeneous consumption; none of it links back to `ExpansionProposal` fields.

### M4 — tests and evidence that check planner acceptance instead of execution

- **`iccr_model_can_be_planned_by_poie_plan`** (`crates/poie-iccr/tests/canonical_bridge.rs:396-426`) constructs a model from `doc_from_graph`, **mutates** it (clears process 0's required capabilities at `:401`, replaces its outputs with a `widget` at `:409`), sets the single goal to `Goal::Restore(graph.equipment[0].id)` (`:415-419`) where `equipment[0]` (`bootstrap`) is already `Available`, and only calls `plan(&request).expect(...)` (`:425`). `graph::solve` for an `Available` asset with no `requires` returns `Candidate` with zero steps (`graph.rs:324-434`), so the plan has no actions. The test has no assertion on `goals_met`, `goals_unmet`, `actions`, or execution; it passes even if the planner reports the goal unmet. I ran `cargo test -p poie-iccr --test canonical_bridge iccr_model_can_be_planned_by_poie_plan`: `1 passed; 0 failed; ... finished in 0.00s`. This is exactly the "acceptance by a planner rather than actual execution" failure mode; it is also cited by the peer status audit as the only `poie-plan` bridge test.
- `doc_from_graph` in that file itself sets `creates_assets: vec![]`, `commissions: vec![]` (`canonical_bridge.rs:215-216`); the `plan_production`-based tests that do execute only pass because they manually inject `CreatesAssetDoc` into selected processes (e.g. `:746-766`, `:1048-1060`, `:1530-1540`) and set `verified_on_completion` to match; `graph_from_model` as used by the CLIs cannot produce such a model from a graph (B1).
- `seeded_random_production_graphs_plan_and_execute` (`canonical_bridge.rs:2113-2160`) asserts only `CompletedHorizon` and unique creation ids — it never asserts that the target resource was produced. `seeded_random_graphs_with_failures_keep_invariants` (`:2162-2215`) accepts `CompletedHorizon | Blocked(_)`. `capacity_insufficiency_causes_irreversible_degradation` (`:2741-2845`) executes a hand-built task list `[smelt, stamp]`, not the planner output; the recovered planner output is only asserted to contain `make-press-manual` and is never executed.
- `iccr-user-run`/`iccr-plan-check` tests (`model_cli.rs:130-279`) only test successful integer, healthy, no-wear models; no negative postcondition test exists.
- `exact_plan`/`capacity_exact`/`temporal_replan` unit tests (see B3–B5, B8) use no `requires_equipment`, no health/wear, only one recipe order, integer quantities and `energy_j: 0.0`, which is why the reproduced defects are invisible to the suite.
- Phase evidence: `phase23/REPORT.md:12-13`, `phase97/REPORT.md:14-15`, `phase103/REPORT.md:16` explicitly record the unestablished pieces; the gaps above explain *why* they are unestablished (not just untested). `phase113/ACCEPTANCE.json` nevertheless marks Gate 3/4/8 `COMPLETE (SCOPED)` and cites these phases for "joint production, maintenance, inventory, energy and equipment capacity" (`:163-169`), "all plans remain within human-preset authorization boundaries" (`:211-217`), "new equipment failure, wear and long-term maintenance cost" (`:240-246`), "actual newly executable production capacity" (`:256-262`), "task graph expands dynamically..." (`:180-188`), "autonomous replanning..." (`:190-198`) and user-network CLI evidence (`:463-...`, `:506-...`). Our findings show at least the maintenance/wear, authorization, executable-capacity, dynamic-replanning and CLI-success bullets are not established by the cited code/tests.

## MINOR findings / notes

- `m1`: `crates/poie-iccr/src/bin/iccr-plan-check.rs:16-84` re-implements `model_graph::graph_from_model` and computes `available` separately (`:100-105`) instead of calling `model_graph::{graph_from_model, available_equipment_kinds}`; the copies currently agree, but any future fix to `model_graph.rs` will silently diverge from `iccr-plan-check`.
- `m2`: `production_plan.rs:7-8` says `SearchLimit` is never reported as infeasibility, but the backtrack leak (B3.2) returns `Unreachable` for a feasible graph; and the limit is not actually a bound on firings for repeated runs (B3.3).
- `m3`: `production_plan.rs:183-237` returns `Ok(false)` for a recipe with an unreachable input after it has already planned equipment/inputs; partial side effects include possibly pushed steps from earlier inputs. The same rollback defect affects `ensure_equipment` alternatives (`:138-156`), though the direct producer repro above is sufficient.
- `m4`: `temporal_replan.rs:98` treats any failure whose `kind` was never in `equipment` as an interruption; more generally `EquipmentFailure` is keyed only by kind, so multiple instances/health states cannot be expressed.
- `m5`: `capacity_exact` `statically_infeasible` (`:53-69`) checks `grants_capabilities`/equipment producers statically without capability paths; not a soundness bug by itself (BFS still decides), but it means the static check is only a weak pre-filter and may spend budget slower; the `Infeasible` claim must rely on full search.
- `m6`: `expansion_integration.rs:290-312` does not test energy flows, `failure_modes`, upkeep, external inputs, non-integral quantities, or execution; `phase23` tests only `Modeled` threshold, weaker than base-01 `Demonstrated` operating threshold.

## Reproductions (commands / artifacts)

All commands below were executed from `/Users/hao/Documents/poieweave` against binaries built from `e842b4a9` (before/independent of the later `capacity_exact` worktree edit; see integrity note). `/tmp/iccr3-*` files are the ephemeral inputs/harnesses; they were not committed.

**CLI reproductions** (models self-contained in `/tmp`; exact output summarised in B1/B2/B7):

```bash
./target/debug/iccr-plan-check /tmp/iccr3-wear-model.toml part
./target/debug/iccr-user-run  /tmp/iccr3-wear-model.toml part
# -> feasible:true; executed:true; Blocked(capability_missing ...); final {"ore":8.0,"steel":2.0}; exit 0

./target/debug/iccr-user-run  /tmp/iccr3-time-model.toml part
# -> feasible:true; executed:true; IncompleteAtHorizon("initial repair"); final {"ore":5.0}; exit 0

./target/debug/iccr-plan-check /tmp/iccr3-frac-model.toml steel
./target/debug/iccr-user-run  /tmp/iccr3-frac-model.toml steel
# -> feasible:true; executed:true; CompletedHorizon; final {"ore":1.0,"steel":0.6}; target was 1; exit 0

./target/debug/iccr-user-run  /tmp/iccr3-energy-model.toml steel
# -> feasible:true; executed:true; Blocked("insufficient electric-energy at step completion"); exit 0

./target/debug/iccr-user-run  /tmp/iccr3-auth-model.toml part
# -> feasible:true; executed:true; Blocked(capability_missing ... authorized provider); exit 0

./target/debug/iccr-user-run  /tmp/iccr3-modeled-model.toml part
# -> feasible:true; executed:true; CompletedHorizon; final {"part":1.0,"steel":0.0}; modeled capability/process executed
```

**Rust harnesses** (compiled with the built `libpoie_iccr` rlib; each is a standalone `fn main`):

```bash
rustc --edition 2021 -L dependency=target/debug/deps \
  --extern poie_iccr=target/debug/deps/libpoie_iccr-f64a522fedab5579.rlib \
  /tmp/iccr3_repro.rs -o /tmp/iccr3_repro && /tmp/iccr3_repro
# A. production_plan unverified create -> Ok([make-press, stamp]); reproduction final {"steel":0.0}; exact_plan Infeasible
# B. exact_plan requires_equipment with no press -> Optimal { smelt x1, cost:1 }
# D. capacity_exact free capability with only base equipment -> Optimal { ["free-cap","make-part"] }
# E. production_plan fractional -> Ok([smelt x1]); temporal_replan -> completed:false, target_output:0.6

rustc --edition 2021 -L dependency=target/debug/deps \
  --extern poie_iccr=target/debug/deps/libpoie_iccr-f64a522fedab5579.rlib \
  /tmp/iccr3_repro_c.rs -o /tmp/iccr3_repro_c && /tmp/iccr3_repro_c
# C. capacity_exact [prep1,prep0,make], budget100 -> Infeasible
# C. [prep0,prep1,make], budget100 -> Optimal { ["prep0","make"], energy_j:5.0 }

rustc --edition 2021 -L dependency=target/debug/deps \
  --extern poie_iccr=target/debug/deps/libpoie_iccr-f64a522fedab5579.rlib \
  /tmp/iccr3_repro_backtrack.rs -o /tmp/iccr3_repro_backtrack && /tmp/iccr3_repro_backtrack
# H. P1(a,b) then P2(a), initial a=1 -> Err(Unreachable("x")); P2 first -> Ok([P2])
# I. max_steps=2 -> Ok([grind runs=3, assemble runs=1]) (4 firings)

rustc --edition 2021 -L dependency=target/debug/deps \
  --extern poie_iccr=target/debug/deps/libpoie_iccr-f64a522fedab5579.rlib \
  /tmp/iccr3_repro_auth.rs -o /tmp/iccr3_repro_auth && /tmp/iccr3_repro_auth
# F1. allowed caps {stamp}, allowed equipment {}, initial press -> Ok([stamp])  (equipment allowlist bypass)
# F2. unauthorized equipment producer, capability-only recipe -> Err(Unreachable("part")) (not Unauthorized)
# G. temporal failure of nonexistent kind, replan=false -> completed:false, interruptions:1

rustc --edition 2021 -L dependency=target/debug/deps \
  --extern poie_iccr=target/debug/deps/libpoie_iccr-f64a522fedab5579.rlib \
  /tmp/iccr3_repro_exact_order.rs -o /tmp/iccr3_repro_exact_order && /tmp/iccr3_repro_exact_order
# [stamp, make-press] -> Infeasible; [make-press, stamp] -> Optimal cost 2

# poie-plan two-goal double-spend
rustc --edition 2021 -L dependency=target/debug/deps \
  --extern poie_plan=target/debug/deps/libpoie_plan-c01eaddec90a08af.rlib \
  --extern poie_ontology=target/debug/deps/libpoie_ontology-2a800ba4d838e675.rlib \
  /tmp/iccr3_repro_plan.rs -o /tmp/iccr3_repro_plan && /tmp/iccr3_repro_plan
# goals_met=[restore:pump-a, restore:pump-b]; both actions allocate ("sleeve", 1.0) from 1 sleeve
```

`cargo test -p poie-iccr --test canonical_bridge iccr_model_can_be_planned_by_poie_plan` was also run: passed (1 test, 0.00 s), confirming the named test is vacuous as described.

## Files inspected

- `crates/poie-iccr/src/{production_plan,exact_plan,capacity_exact,temporal_replan,expansion,expansion_future,expansion_integration,expansion_value,model_graph,executable,reproduction,model}.rs`
- `crates/poie-iccr/src/bin/{iccr-plan-check,iccr-user-run,iccr-exact-scale}.rs`
- `crates/poie-iccr/tests/{canonical_bridge,model_cli,exact_oracle,exact_boundary}.rs`
- `crates/poie-plan/src/{plan,baselines,replan,sap}.rs` and `crates/poie-plan/tests/plan_properties.rs`
- `crates/poie-expansion/src/{proposal,structural,temporal,lib}.rs` and `crates/poie-expansion/tests/{vec_accounting,expansion_properties}.rs`
- `crates/poie-whatif/src/{lib,promotion,replay,timed}.rs` and `apps/desktop/src-tauri/src/whatif.rs` (promotion gate)
- `crates/poie-viability/src/{engine,native_expansion}.rs`
- `crates/poie-ontology/src/{graph,model}.rs`
- `docs/iccr2/UNIFIED-SEMANTICS.md`
- Evidence: `audit/iccr2/phase{23,97,103,8,25,31,40,46,50,59,67,91,113}/` (plus `phase12/29/35/54/55/73/78/89` reports for expansion claims), `audit/iccr2/STATUS.json`, `audit/iccr2/phase113/ACCEPTANCE.json`.

## Evidence limits

- Reproductions for B1/B2/B7 used `target/debug` binaries and rlibs built during the audit; exact build flags are those of the repo's cargo workspace. The B5 counterexamples were observed before the uncommitted worktree edit and should be re-run against the final baseline of record.
- `poie-expansion` has no CLI entry point; B6 is based on source-level tracing plus existing unit tests (`cargo test -p poie-expansion` not separately run here). `poie-plan` two-goal and exact/capacity harnesses link the built rlibs rather than adding tests to the repo, because this audit is read-only.
- The parser/runtime code paths of the canonical engine were inspected but not exhaustively audited; the `electric-energy` output debit (`engine.rs:1725-1733`) and lack of `capability_verification`/`process.verification` checks in `usable_provider` should be cross-checked by the engine auditor (task-1).
