# ICCR-II Report — phases 1–113

Baseline `a80d24b0`; certificate head **v57**; 113 phases and 173 pre-registered
non-claims. Every phase has a PREREG, REPORT and CLAIMS file.

## Native creation and lifecycle (Gate 1)

- Phases 1–7: native creation schema, deterministic identities, provenance,
  commissioning, step-boundary enforcement, health/wear, repair/scrap.
- Phases 13–14: lineage/health trace persistence and three-generation recovery.
- Phase 93: lifecycle event-stream audit (create/commission/degrade/fail/repair/
  scrap capability visibility).
- Phase 94: canonical scrap material recovery feeds downstream production (v56).
- Phases 100–101: native lifecycle export and scrap export.
- Phase 108: explicit `scrapped_assets` outcome transaction; outcome-only scrap
  distinction (v57).

## Capability enforcement (Gate 2)

- Step capability/health/quality/capacity enforcement, immediate loss on
  failure/scrap, commissioning auto-availability.
- External issuer identity tokens, expiry and mid-run revocation.
- Health trace audit, quality timeline audit, mid-run event timeline audit.
- Atomic-wear contract boundary (`AtomicAtCompletion` vs out-of-contract
  `LinearInStep`), sampling gap audit.

## Planning, replanning and expansion (Gate 3/4)

- Recursive first-feasible planning, plan->native execution, exact
  Optimal/Feasible/Infeasible/SearchLimit baseline, capability-gated exact
  planning, capacity+energy-coupled exact small BFS (phase 103).
- Seeded failure/scarcity closed-loop replanning; temporal replanning loop
  (phase 97); continuous-time failure interruption with replan from inventory.
- Native net expansion accounting positive/zero/negative, construction-period
  service loss, maintenance/failure cost, external dependency, future
  reproduction potential, endogenous price feedback, two-market coupled
  equilibrium (phase 102), shared `poie-expansion` structural evaluation.

## Sustainability (Gate 5)

- Bounded finite sustainable region/policy synthesis, disturbance robustness
  with preserved negative result (robust region empty).
- One-counter subclass with two independent provers/verifier.
- Matrix linear invariants; affine offset invariants (phase 98); soundness fix
  requiring strictly positive weights and componentwise threshold closure in
  Rust and Python provers/verifiers.

## Native ecosystem (Gate 6)

- 16/64/256/1024 structural and execution scales; three-generation lineage;
  recovery; new-equipment execution; irreversible degradation; random-failure
  closed-loop replanning; writer race, TTL lease, quorum fence, automatic
  substitution; scrap-to-material-to-reproduction.
- Quorum certificate + equivocation detection (phase 104), localhost TCP quorum
  vote exchange (phase 105), two-phase quorum lock model (phase 106),
  TCP two-phase promise/accept exchange (phase 107).

## Independent verification (Gate 7)

- Python reference executor cross-checks for creation/lineage/timing/firing
  order/inventory/energy/occupancy; final asset status/health/capabilities
  (phase 109); repaired records and capability net delta (phase 110).
- Pre-registered held-out mutants 7/7, seeded random mutants 24/24, random
  production graph 24/24, occupancy structural 3/3; mutation adequacy manifest
  58/58. Semantic mutants, counterexample reduction, random DAG legal/illegal
  schedule properties, checkpoint crash differential, v12 vs full-v1 snapshot
  differential, legacy v11 envelope and phase21r payload migration.

## Scale, integration and evidence (Gate 8)

- 16/64/256/1024 structural, planning and native execution diagnostics;
  creation-heavy 1024; long-run 16–128; exact search states, optimality gap,
  unresolved ratio; user model/plan/run CLIs and single-command runner.
- Allocator bytes/peak attribution and 5-run bounded live growth (phase 99).
- v1–v57 certificate chain; historical freeze v1–v56; machine-readable
  STATUS/CLAIMS/adequacy manifest; capability matrix; this declaration,
  report and final audit kept in sync by `scripts/check-iccr2-status.py`.
