# Poieweave Capability and Evidence Matrix

Baseline: S5-V N31 `80b21230`; ICCR-III audit baseline: `e842b4a9` (corrected; current main is whatever this matrix ships with).

This matrix is the single index for what is executable, what is independently
verified, what is explicitly not established, and what is externally blocked.

## Verified capabilities

| Capability | Status | Evidence |
| --- | --- | --- |
| canonical static DAG, multi-step tasks | VERIFIED (SCOPED) | `audit/phase32`–`audit/phase34` |
| runtime step-level closure release | VERIFIED (SCOPED) | `audit/phase36` |
| capacity >1 scheduling/execution | VERIFIED (SCOPED) | `audit/phase37` |
| capacity failure interrupts repair | VERIFIED (SCOPED) | `audit/phase38` |
| canonical dynamic graph execution from checkpoint | VERIFIED (SCOPED) | `audit/phase46` |
| dynamic round auth + attempt + lineage binding | VERIFIED (SCOPED) | `audit/phase56` |
| round journal, atomic attempt record, two-phase round | VERIFIED (SCOPED) | `audit/phase57`–`audit/phase59` |
| checkpoint/round bundle, lease+bundle commit | VERIFIED (SCOPED) | `audit/phase60`–`audit/phase61` |
| controlled crash-point bundle audit | VERIFIED (SCOPED) | `audit/phase62` |
| lease/gate/journal/bundle audit chain + verifier | VERIFIED (SCOPED) | `audit/phase76`–`audit/phase77` |
| cross-site chain comparison + recovery decision/execution | VERIFIED (SCOPED) | `audit/phase78`–`audit/phase80` |
| single active-site switch + active-site-bound gate | VERIFIED (SCOPED) | `audit/phase81`–`audit/phase82` |
| recovery switch drills (file + localhost TCP) | VERIFIED (SCOPED) | `audit/phase83`–`audit/phase84` |
| full checkpoint serialization/recovery | VERIFIED (SCOPED) | `audit/phase50` |
| SIGKILL crash audit, concurrent writer observation | VERIFIED (SCOPED) | `audit/phase51`–`audit/phase52` |
| fenced writer lease, expiry/takeover | VERIFIED (SCOPED) | `audit/phase53`–`audit/phase54` |
| two-site lease partition safety | VERIFIED (SCOPED) | `audit/phase42`, `audit/phase55` |
| local + expiry-aware + lease-bound exactly-once gate | VERIFIED (SCOPED) | `audit/phase72`–`audit/phase74` |
| two-site lease-bound gate over localhost TCP | VERIFIED (SCOPED) | `audit/phase75` |
| bounded recursive production accounting | VERIFIED (SCOPED) | `audit/phase35` |
| bounded-observation maintenance | VERIFIED (SCOPED) | `audit/phase39` |
| state-driven DAG replanning simulation | VERIFIED (SCOPED) | `audit/phase40` |
| bounded multi-attempt authorization | VERIFIED (SCOPED) | `audit/phase41` |
| independent step inventory ledger | VERIFIED (SCOPED) | `audit/phase45` |
| step-timed material flow (explicit groups) | VERIFIED (SCOPED) | `audit/phase66` |
| dynamic graph material flow | VERIFIED (SCOPED) | `audit/phase68` |
| step process energy accounting | VERIFIED (SCOPED) | `audit/phase91` |
| resume fast-path process energy | VERIFIED (SCOPED) | `audit/phase92` |
| energy ledger/inventory reconciliation | VERIFIED (SCOPED) | `audit/phase90` |
| joint step energy/material planning | VERIFIED (SCOPED) | `audit/phase69` |
| minimum-energy feasible group selection | VERIFIED (SCOPED) | `audit/phase93` |
| energy-optimal dynamic round | VERIFIED (SCOPED) | `audit/phase94` |
| cross-round energy accumulation + scarcity switch | VERIFIED (SCOPED) | `audit/phase95` |
| weighted multi-objective selection | VERIFIED (SCOPED) | `audit/phase96` |
| multi-objective choice in dynamic round | VERIFIED (SCOPED) | `audit/phase97` |
| 3-round / 10-round multi-objective accumulation | VERIFIED (SCOPED) | `audit/phase98`–`audit/phase99` |
| weight sensitivity sweep | VERIFIED (SCOPED) | `audit/phase100` |
| dynamic-round weight sensitivity | VERIFIED (SCOPED) | `audit/phase101` |
| discrete belief-state estimation | VERIFIED (SCOPED) | `audit/phase102` |
| belief-driven dynamic round selection | VERIFIED (SCOPED) | `audit/phase103` |
| observation strength sensitivity | VERIFIED (SCOPED) | `audit/phase104` |
| belief/multi-objective closed loop + audit chain | VERIFIED (SCOPED) | `audit/phase105` |
| joint plan vs engine execution conformance | VERIFIED (SCOPED) | `audit/phase106` |
| canonical DAG scheduler conformance (128 graphs) | VERIFIED (SCOPED) | `audit/phase33` |
| strict certificate / replay verification | VERIFIED | `audit/phase29`–`audit/phase30` |
| ICCR typed production hypergraph | VERIFIED (SCOPED) | `audit/iccr/phase1` |
| ICCR structural closure / exact integer bootstrap | VERIFIED (SCOPED) | `audit/iccr/phase3` |
| ICCR recursive reproduction semantic core | VERIFIED (SCOPED) | `audit/iccr/phase4` |
| ICCR finite-horizon cycle certificate | VERIFIED (SCOPED) | `audit/iccr/phase5` |
| ICCR net expansion component accounting | VERIFIED (SCOPED) | `audit/iccr/phase6` |
| ICCR scale gradient 16/64/256/1024 | VERIFIED (DIAGNOSTIC) | `audit/iccr/phase7` |
| ICCR parameterized virtual ecosystem | VERIFIED (SCOPED) | `audit/iccr/phase7` |
| ICCR canonical engine adapter bridge | VERIFIED (SCOPED) | `audit/iccr/phase8` |
| ICCR versioned report / certificate | VERIFIED (SCOPED) | `audit/iccr/phase9` |
| ICCR bounded inductive invariant | VERIFIED (SCOPED) | `audit/iccr/phase12` |
| ICCR adapter preflight capability block | VERIFIED (SCOPED) | `audit/iccr/phase13` |
| ICCR failure loss + replacement recovery | VERIFIED (SCOPED) | `audit/iccr/phase14` |
| ICCR deterministic recovery policy | VERIFIED (SCOPED) | `audit/iccr/phase15` |
| ICCR seeded stochastic failure ecosystem | VERIFIED (SCOPED) | `audit/iccr/phase16` |
| ICCR model planner compatibility | VERIFIED (SCOPED) | `audit/iccr/phase17` |
| ICCR randomized cross-implementation agreement | VERIFIED (SCOPED, 20 graphs) | `audit/iccr/phase18` |
| ICCR-II native asset creation (explicit group slice) | VERIFIED (SCOPED) | `audit/iccr2/phase2` |
| ICCR-II creation trace persistence + commissioning | VERIFIED (SCOPED) | `audit/iccr2/phase3` |
| ICCR-II step capability enforcement + native asset use | VERIFIED (SCOPED) | `audit/iccr2/phase4` |
| ICCR-II asset health wear + health-aware enforcement | VERIFIED (SCOPED) | `audit/iccr2/phase5` |
| ICCR-II native repair/scrap lifecycle | VERIFIED (SCOPED) | `audit/iccr2/phase6` |
| ICCR-II wear-driven failure/degradation | VERIFIED (SCOPED) | `audit/iccr2/phase7` |
| ICCR-II recursive planner -> native execution | VERIFIED (SCOPED) | `audit/iccr2/phase8` |
| ICCR-II three-generation native reproduction | VERIFIED (SCOPED) | `audit/iccr2/phase9` |
| ICCR-II independent native reference executor | VERIFIED (SCOPED) | `audit/iccr2/phase10` |
| ICCR-II firing/creation trace cross-check | VERIFIED (SCOPED) | `audit/iccr2/phase10` |
| ICCR-II state-aware replanning -> native execution | VERIFIED (SCOPED) | `audit/iccr2/phase11` |
| ICCR-II native net expansion accounting | VERIFIED (SCOPED) | `audit/iccr2/phase12` |
| ICCR-II lineage/health trace persistence | VERIFIED (SCOPED) | `audit/iccr2/phase13` |
| ICCR-II three-generation failure recovery | VERIFIED (SCOPED) | `audit/iccr2/phase14` |
| ICCR-II energy ledger cross-check | VERIFIED (SCOPED) | `audit/iccr2/phase15` |
| ICCR-II planning scale diagnostics | VERIFIED (DIAGNOSTIC) | `audit/iccr2/phase16` |
| ICCR-II native execution scale diagnostics | VERIFIED (DIAGNOSTIC) | `audit/iccr2/phase17` |
| ICCR-II long-run expansion classes | VERIFIED (SCOPED) | `audit/iccr2/phase18` |
| ICCR-II seeded failure/scarcity closed-loop replanning | VERIFIED (SCOPED) | `audit/iccr2/phase19` |
| ICCR-II finite-state sustainable region | VERIFIED (BOUNDED ABSTRACTION) | `audit/iccr2/phase20` |
| ICCR-II repair lifecycle cross-check | VERIFIED (SCOPED) | `audit/iccr2/phase21` |
| ICCR-II checkpoint/resume native creation equivalence | VERIFIED (SCOPED) | `audit/iccr2/phase22` |
| ICCR-II shared expansion semantics via poie-expansion | VERIFIED (SCOPED) | `audit/iccr2/phase23` |
| ICCR-II finite sustainability under disturbances | VERIFIED (BOUNDED; NEGATIVE ROBUSTNESS) | `audit/iccr2/phase24` |
| ICCR-II exact small-scale planning baseline | VERIFIED (BOUNDED DOMAIN) | `audit/iccr2/phase25` |
| ICCR-II capability authorization enforcement | VERIFIED (SCOPED) | `audit/iccr2/phase26` |
| ICCR-II occupancy/release event cross-check | VERIFIED (SCOPED) | `audit/iccr2/phase27` |
| ICCR-II seeded random graphs with failures | VERIFIED (SCOPED) | `audit/iccr2/phase28` |
| ICCR-II construction loss and maintenance cost | VERIFIED (SCOPED) | `audit/iccr2/phase29` |
| ICCR-II occupied-asset capacity enforcement | VERIFIED (SCOPED) | `audit/iccr2/phase30` |
| ICCR-II authorization-bounded planning | VERIFIED (SCOPED) | `audit/iccr2/phase31` |
| ICCR-II semantic mutants + counterexample reduction | VERIFIED (SCOPED) | `audit/iccr2/phase32` |
| ICCR-II random crash points + durable checkpoint | VERIFIED (SCOPED) | `audit/iccr2/phase33` |
| ICCR-II inductive invariant for unbounded subclass | VERIFIED (SCOPED SUBCLASS) | `audit/iccr2/phase34` |
| ICCR-II external dependency change + future reproduction potential | VERIFIED (SCOPED) | `audit/iccr2/phase35` |
| ICCR-II held-out semantic mutant suite | VERIFIED (7 MUTANTS) | `audit/iccr2/phase36` |
| ICCR-II irreversible degradation from scarcity | VERIFIED (SCOPED) | `audit/iccr2/phase37` |
| ICCR-II creation-heavy and long-run scale | VERIFIED (DIAGNOSTIC) | `audit/iccr2/phase38` |
| ICCR-II lot quality gate | VERIFIED (SCOPED) | `audit/iccr2/phase39` |
| ICCR-II legacy/native semantic difference reproduction | VERIFIED (SCOPED) | `audit/iccr2/phase40` |
| ICCR-II continuous stochastic failure replay | VERIFIED (SCOPED) | `audit/iccr2/phase41` |
| ICCR-II legal trace equivalence for scheduling | VERIFIED (SCOPED) | `audit/iccr2/phase42` |
| ICCR-II search-state and memory diagnostics | VERIFIED (DIAGNOSTIC) | `audit/iccr2/phase43` |
| ICCR-II sustainability scope classification | VERIFIED (4 LEVELS) | `audit/iccr2/phase44` |
| ICCR-II user model validation CLI | VERIFIED (SCOPED) | `audit/iccr2/phase45` |
| ICCR-II exact optimality/infeasibility boundary | VERIFIED (SCOPED) | `audit/iccr2/phase46` |
| ICCR-II process-kill durable checkpoint | VERIFIED (SCOPED) | `audit/iccr2/phase47` |
| ICCR-II resume after process kill | VERIFIED (SCOPED) | `audit/iccr2/phase48` |
| ICCR-II crash-recovery differential | VERIFIED (SCOPED) | `audit/iccr2/phase49` |
| ICCR-II user-network planning CLI | VERIFIED (SCOPED) | `audit/iccr2/phase50` |
| ICCR-II user-network end-to-end execution | VERIFIED (SCOPED) | `audit/iccr2/phase51` |
| ICCR-II mid-run authorization revocation | VERIFIED (SCOPED) | `audit/iccr2/phase52` |
| ICCR-II external issuer identity tokens | VERIFIED (SCOPED) | `audit/iccr2/phase53` |
| ICCR-II opportunity-cost-aware expansion valuation | VERIFIED (SCOPED) | `audit/iccr2/phase54` |
| ICCR-II external dependency price changes | VERIFIED (SCOPED) | `audit/iccr2/phase55` |
| ICCR-II concurrent process crash recovery | VERIFIED (SCOPED) | `audit/iccr2/phase56` |
| ICCR-II simultaneous asset failures | VERIFIED (SCOPED) | `audit/iccr2/phase57` |
| ICCR-II optimality gap and unresolved ratio | VERIFIED (SCOPED) | `audit/iccr2/phase58` |
| ICCR-II user plan-to-run CLI pipeline | VERIFIED (SCOPED) | `audit/iccr2/phase59` |
| ICCR-II one-counter safety proof | VERIFIED (SCOPED SUBCLASS) | `audit/iccr2/phase60` |
| ICCR-II multi-counter linear invariant | VERIFIED (SCOPED SUBCLASS) | `audit/iccr2/phase61` |
| ICCR-II seeded random mutation campaign | VERIFIED (24/24) | `audit/iccr2/phase62` |
| ICCR-II machine-checkable invariant certificates | VERIFIED (SCOPED) | `audit/iccr2/phase63` |
| ICCR-II identity token enforcement in canonical steps | VERIFIED (SCOPED) | `audit/iccr2/phase64` |
| ICCR-II legacy checkpoint envelope migration | VERIFIED (DECLARED V11) | `audit/iccr2/phase65` |
| ICCR-II concurrent writer lease exclusion | VERIFIED (SCOPED) | `audit/iccr2/phase66` |
| ICCR-II single-command user network runner | VERIFIED (SCOPED) | `audit/iccr2/phase67` |
| ICCR-II canonical health degradation trace audit | VERIFIED (SCOPED) | `audit/iccr2/phase68` |
| ICCR-II random-graph mutant campaign | VERIFIED (24/24) | `audit/iccr2/phase69` |
| ICCR-II independent invariant verifier | VERIFIED (SCOPED) | `audit/iccr2/phase70` |
| ICCR-II stale writer-lease guard recovery | VERIFIED (SCOPED) | `audit/iccr2/phase71` |
| ICCR-II scale exactness and gap 16/64/256 | VERIFIED (SCOPED, CHAIN) | `audit/iccr2/phase72` |
| ICCR-II future reproduction potential pricing | VERIFIED (SCOPED) | `audit/iccr2/phase73` |
| ICCR-II creation-dense 256 scale | VERIFIED (SCOPED) | `audit/iccr2/phase74` |
| ICCR-II sub-step health sampling gap | VERIFIED (COUNTEREXAMPLE) | `audit/iccr2/phase75` |
| ICCR-II atomic wear contract resolution | VERIFIED (DECLARED) | `audit/iccr2/phase76` |
| ICCR-II creation-dense 1024 scale | VERIFIED (SCOPED) | `audit/iccr2/phase77` |
| ICCR-II net expansion under common failure | VERIFIED (SCOPED) | `audit/iccr2/phase78` |
| ICCR-II historical phase21r checkpoint migration | VERIFIED (LOSSY SCOPED) | `audit/iccr2/phase79` |
| ICCR-II property-based schedule equivalence | VERIFIED (8 SEEDS) | `audit/iccr2/phase80` |
| ICCR-II automatic recovery within pre-authorized policy | VERIFIED (SCOPED) | `audit/iccr2/phase81` |
| ICCR-II independent Python one-counter prover | VERIFIED (SCOPED) | `audit/iccr2/phase82` |
| ICCR-II endogenous price feedback | VERIFIED (SCOPED TOY MARKET) | `audit/iccr2/phase83` |
| ICCR-II independent Python matrix prover | VERIFIED (SCOPED) | `audit/iccr2/phase84` |
| ICCR-II exact plan vs brute-force oracle | VERIFIED (8 SEEDS) | `audit/iccr2/phase85` |
| ICCR-II quorum writer fence model | VERIFIED (SCOPED MODEL) | `audit/iccr2/phase86` |
| ICCR-II allocator-level attribution (single run) | VERIFIED (SCOPED) | `audit/iccr2/phase87` |
| ICCR-II quality gate and timeline audit | VERIFIED (SCOPED) | `audit/iccr2/phase88` |
| ICCR-II construction service loss vs expansion gain | VERIFIED (SCOPED) | `audit/iccr2/phase89` |
| ICCR-II cross-version crash differential (v12 vs full v1) | VERIFIED (SCOPED) | `audit/iccr2/phase90` |
| ICCR-II capability-gated exact planning | VERIFIED (SCOPED) | `audit/iccr2/phase91` |
| ICCR-II scrap-to-material recycling accounting | VERIFIED (SCOPED MODEL) | `audit/iccr2/phase92` |
| ICCR-II asset lifecycle event audit | VERIFIED (SCOPED MODEL) | `audit/iccr2/phase93` |
| ICCR-II canonical scrap material recovery | VERIFIED (SCOPED) | `audit/iccr2/phase94` |
| ICCR-II mid-run event timeline audit | VERIFIED (SCOPED MODEL) | `audit/iccr2/phase95` |
| ICCR-II structural mutants and mutation adequacy | VERIFIED (58/58) | `audit/iccr2/phase96` |
| ICCR-II continuous-time replanning loop | VERIFIED (SCOPED) | `audit/iccr2/phase97` |
| ICCR-II affine offset invariants and soundness correction | VERIFIED (SCOPED) | `audit/iccr2/phase98` |
| ICCR-II allocator peak and bounded live growth | VERIFIED (SCOPED) | `audit/iccr2/phase99` |
| ICCR-II native lifecycle export and audit | VERIFIED (SCOPED) | `audit/iccr2/phase100` |
| ICCR-II scrap-vs-failure lifecycle export via model | VERIFIED (SCOPED) | `audit/iccr2/phase101` |
| ICCR-II two-market coupled equilibrium | VERIFIED (SCOPED TOY MODEL) | `audit/iccr2/phase102` |
| ICCR-II capacity- and energy-coupled exact planning | VERIFIED (SCOPED SMALL) | `audit/iccr2/phase103` |
| ICCR-II authenticated quorum certificates and equivocation detection | VERIFIED (SCOPED MODEL) | `audit/iccr2/phase104` |
| ICCR-II localhost TCP quorum exchange | VERIFIED (SCOPED LOCALHOST) | `audit/iccr2/phase105` |
| ICCR-II two-phase quorum lock protocol safety | VERIFIED (SCOPED MODEL) | `audit/iccr2/phase106` |
| ICCR-II two-phase quorum protocol over TCP | VERIFIED (SCOPED LOCALHOST) | `audit/iccr2/phase107` |
| ICCR-II outcome-only scrap distinction (v57) | VERIFIED (SCOPED) | `audit/iccr2/phase108` |
| ICCR-II asset status/health/capability snapshot comparison | VERIFIED (SCOPED) | `audit/iccr2/phase109` |
| ICCR-II repair snapshot and capability net delta | VERIFIED (SCOPED) | `audit/iccr2/phase110` |
| ICCR-II historical scenario corpus differential | VERIFIED (10 MODELS) | `audit/iccr2/phase111` |
| ICCR-II narrative evidence reconciliation | VERIFIED (CHECKER) | `audit/iccr2/phase112` |
| ICCR-II native lifecycle/capability enforcement | PARTIAL (EXPLICIT GROUPS; ICCR-II acceptance retracted) | `audit/iccr3/round1/audit-status.md` |
| ICCR-II final scoped acceptance (Gates 0–8) | RETRACTED — NOT YET ACHIEVED | `audit/iccr3/round1/CORRECTION-ICCR2.md` |
| ICCR ecosystem transport/repair layers | VERIFIED (SCOPED) | `audit/iccr/phase14` |
| ICCR final scoped report / boundaries | ESTABLISHED (SCOPED) | `docs/iccr/ICCR-FINAL-SCOPED-REPORT.md` |
| v1–v56 certificate chain frozen; v57 issued | FROZEN / ISSUED (chain completeness audit in progress) | `docs/research/canonical-claim-certificate-index-v57.json` |

## Explicitly not established

```text
GENERAL REPLANNING VALIDITY
ARBITRARY TASK-GRAPH VALIDITY
MULTI-ATTEMPT REPLANNING (beyond bounded scoped experiments)
AUTONOMOUS AUTHORIZATION
LEVEL 3 PLANNING INDEPENDENCE
DISTRIBUTED EXACTLY-ONCE
FULL S2 CROSS-MODEL VALIDITY
PHYSICAL-WORLD CORRECTNESS
INDUSTRIAL SAFETY CERTIFICATION
real distributed consensus / multi-host partition transport
global or Pareto multi-objective optimality
POMDP optimal policy / learned observation model
continuous / correlated uncertainty
```

## Externally blocked

| Capability | Reason |
| --- | --- |
| cross-host real partition | no second host / isolated container network |
| hardware power-loss durability | no controlled power-loss/block-device fault rig |
| physical industrial validation | no hardware-in-the-loop or testbed |
| industrial safety certification | no external certification body |
| external benchmark dataset | no local dataset; CI is offline |

These are recorded as BLOCKED, not as PASS. No hardware, physical, external
review or certification result is claimed.

## How to reproduce

```bash
cargo test -q -p poie-viability --test n21r_checkpoint
cargo test -q -p poie-viability --test checkpoint_crash
cargo test -q -p poie-viability --lib
./scripts/check-all.sh
```
