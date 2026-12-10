# Industrial Capability Closure & Recursive Reproduction — Scoped Report

Status: **ESTABLISHED (SCOPED)** for the implemented model, tests, scale
diagnostics and certificate chain; **NOT** an industrial, physical or safety
certification. This report states the model, verified scale, complexity,
external dependencies, unresolved issues and physical-validity boundary.

## 1. Applicable model

`iccr-model/1` (see [ICCR-MODEL-SPEC-v1.md](ICCR-MODEL-SPEC-v1.md)):

- typed resources, equipment types/instances with health and verification;
- recipes with AND/OR routes, multiple inputs/outputs, by-products/waste,
  capabilities, required equipment, duration, energy and verification;
- structural least-fixed-point capability closure;
- exact integer executable bootstrap search with witnesses and search limits;
- deterministic multi-cycle recursive reproduction with equipment
  manufacturing, commissioning/verification and wear;
- finite-horizon repeated-state certificates and bounded inductive invariant
  checks;
- net expansion component accounting with conservative verdict rules;
- parameterized virtual ecosystem and 16/64/256/1024-node scale diagnostics;
- versioned report/certificate (`poie.iccr-report/1`) and canonical adapter
  bridge.

Model boundaries: no timed/exclusive-capacity scheduling in the exact BFS, no
engine-native equipment creation, no stochastic failure model, no transport
network, no repair-policy synthesis, no physical calibration.

## 2. Verified claims (scoped)

| Area | Status | Evidence |
| --- | --- | --- |
| formal model and P1–P6 | VERIFIED (SCOPED) | `docs/iccr/GATE0-FORMAL-MODEL.md` |
| typed production hypergraph | VERIFIED (SCOPED) | `audit/iccr/phase1` |
| structural closure / bootstrap / cut analysis | VERIFIED (SCOPED) | `audit/iccr/phase1`–`phase3` |
| independent Python structural + executable oracle | VERIFIED (SCOPED, pre-registered cases) | `audit/iccr/phase2`, `phase10` |
| randomized cross-implementation agreement (20 graphs, closure/bootstrap/executable) | VERIFIED (SCOPED) | `audit/iccr/phase18` |
| recursive reproduction semantic core | VERIFIED (SCOPED) | `audit/iccr/phase4` |
| finite-horizon cycle certificates | VERIFIED (SCOPED) | `audit/iccr/phase5` |
| bounded inductive invariant | VERIFIED (SCOPED) | `audit/iccr/phase12` |
| net expansion accounting incl. positive/zero/negative | VERIFIED (SCOPED) | `audit/iccr/phase6`, `phase10` |
| scale diagnostics 16/64/256/1024 | VERIFIED (DIAGNOSTIC) | `audit/iccr/phase7/scale.json` |
| parameterized ecosystem | VERIFIED (SCOPED) | `audit/iccr/phase7` |
| canonical adapter bridge + ICCR preflight gate | VERIFIED (SCOPED) | `audit/iccr/phase8`, `phase13` |
| failure loss + replacement recovery | VERIFIED (SCOPED) | `audit/iccr/phase14` |
| deterministic recovery policy with trace | VERIFIED (SCOPED) | `audit/iccr/phase15` |
| ecosystem transport/repair layers | VERIFIED (SCOPED) | `audit/iccr/phase14` |
| seeded stochastic failures + recovery | VERIFIED (SCOPED) | `audit/iccr/phase16` |
| property/mutation/counterexample reduction | VERIFIED (SCOPED) | `audit/iccr/phase10`, `phase11` |
| versioned report/certificate + CLI | VERIFIED (SCOPED) | `audit/iccr/phase9` |
| planner compatibility of ICCR-derived Model | VERIFIED (SCOPED) | `audit/iccr/phase17` |

## 3. Verified scale

| nodes | recipes | closure time (ms) | producible resources | blocked |
| ---: | ---: | ---: | ---: | ---: |
| 16 | 16 | 0.097 | 17 | 0 |
| 64 | 64 | 0.391 | 65 | 0 |
| 256 | 256 | 1.518 | 257 | 0 |
| 1024 | 1024 | 6.634 | 1025 | 0 |

These are chain stress diagnostics on a single host; they are not a claim about
arbitrary industrial networks.

## 4. Computational complexity (implemented algorithms)

- structural closure: monotone fixed point; O(passes × recipes × inputs),
  passes ≤ number of newly enabled recipes/resources;
- minimal bootstrap: exhaustive over supplied candidate bundles, O(2^|C|)
  closure tests, superset pruning; budget exhaustion = `SearchLimit`;
- executable bootstrap: bounded BFS over integer inventory states,
  O(states × recipes); state/depth budget = `SearchLimit`, never infeasible;
- reproduction: deterministic cycle passes, O(cycles × firings × recipes);
- inductive check: explicit-state BFS over bounded abstraction; truncation or
  limit = incomplete;
- scale diagnostics: quadratic fixed-point behavior for chain graphs at 1024
  nodes, measured above.

## 5. External dependencies

- runtime: `serde` and `serde_json` only (workspace crates are not required for
  the core algorithms);
- bridge tests: workspace `poie-ontology` and `poie-viability`;
- independent Python 3 oracle for cross-checks (no third-party Python packages);
- no network, no external benchmark data, no hardware/hosted service.

## 6. Unresolved issues (preserved, not hidden)

```text
canonical engine-native asset creation                     NOT ESTABLISHED
canonical engine-native capability enforcement             NOT ESTABLISHED
  (adapter preflight blocks missing ICCR capabilities; test records the
   explicit-group scheduler divergence)
unbounded/infinite-state sustainability proof              NOT ESTABLISHED
exhaustive mutation score                                  NOT ESTABLISHED
all-depth infeasibility proof                              NOT ESTABLISHED
stochastic failure ecosystem                               NOT ESTABLISHED
full integration into poie-plan / poie-expansion           NOT ESTABLISHED
physical calibration / safety certification                BLOCKED
cross-host physical validation                             BLOCKED
```

## 7. Physical-validity boundary

All results are model-level and software-verified. No physical equipment was
built, installed, commissioned, inspected or certified. No material/energy
conservation claim is made for real plants. The `unverified equipment grants no
capability` rule is a model invariant, not a physical inspection procedure.

## 8. Reproduce

```bash
cargo test -q -p poie-iccr
cargo run -q -p poie-iccr --bin iccr-scale
cargo run -q -p poie-iccr --bin iccr-certificate -- experiments/iccr/gate3-case.json > /tmp/report.json
python3 scripts/verify-iccr-report.py experiments/iccr/gate3-case.json /tmp/report.json
./scripts/check-all.sh
```

## 9. Scoped declaration

The binding declaration is `audit/iccr/DECLARATION.md`. It records that the
result is scoped to the implemented model and lists every unresolved item
without promotion.

## 10. Certificate chain

`v1`–`v40` canonical certificates are frozen and verified; `v40` is the current
chain head. Historical hashes live under `audit/iccr/phase*/historical/`.
