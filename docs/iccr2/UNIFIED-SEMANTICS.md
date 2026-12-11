# ICCR-II Gate 0 — Unified Industrial Semantics Contract

Baseline: `a80d24b0`, `iccr-model/1`, canonical v40. Status: DRAFT contract.
This document fixes the authoritative state and the known semantic split that
ICCR-II must remove. It does not claim that native creation/enforcement exists.

## 1. Single authoritative state

The authoritative industrial state is the pair:

```text
canonical Model  +  canonical execution checkpoint/outcome
```

The ICCR `Hypergraph` must be a *compiled input model*, not a second live state.
No ICCR runtime may hold production inventory/equipment state that is later
"synced" into canonical. Adapter post-sync is an acknowledged temporary bridge
to be eliminated by Gate 1/2; it must never be presented as native integration.

## 2. Semantic mapping (target)

| ICCR concept | canonical target | current state |
| --- | --- | --- |
| resource + quantity | `Resource` + `Lot`/inventory | mapped |
| equipment type + capability | `Asset.provides` + `capability_verification` | mapped |
| equipment instance + health | canonical asset status + health extension (to add) | **missing health** |
| recipe inputs/outputs | `Process.inputs/outputs` | mapped |
| recipe duration/energy | `Process.duration`, energy flows | mapped |
| equipment creation | native asset creation transaction | **missing** |
| commissioning/verification | status transition + evidence | **missing** |
| capability enforcement | scheduler pre/post checks | **missing** |
| inventory authority | engine inventory only | split via adapter sync |
| checkpoint/resume | canonical checkpoint + creation log | **missing creation log** |

## 3. Reproduction of current divergences (negative evidence)

`crates/poie-iccr/tests/canonical_bridge.rs` reproduces:

1. explicit-group scheduler completes a graph with no verified capability
   provider (`canonical_engine_does_not_enforce_iccr_capability_requirements`);
2. canonical outcome does not create ICCR equipment; the adapter must post-sync
   markers (`canonical_outcome_requires_adapter_post_sync`);
3. engine-native verification status is not checked by the scheduler.

These tests are preserved as negative evidence until Gate 1/2 replaces them.

## 4. Versioning and migration

- Contract version: `iccr2-semantics/1` (this document).
- Any canonical engine semantic change requires successor certificates; v1–v40
  stay frozen.
- Ontology extensions must be additive with serde defaults so historical models
  still parse; a schema bump requires explicit migration notes.
- Until native creation/enforcement land, Gate 1/2 remain NOT ESTABLISHED and no
  PARTIAL gate may be declared complete.
