# ICCR-III Model Specification (v0.1 draft)

Baseline model: `ICCR iccr-model/1`, canonical `poie-ontology` Model, certificate
v57. ICCR-III adds dimensions only through versioned, additive model contracts;
all state transitions are executed by the canonical engine and the existing
`poie_ontology::model::Model` remains the single production fact source.

## Required state dimensions and status in v0.1

| # | Dimension | Representation (planned) |
| --- | --- | --- |
| 1 | raw/intermediate/final/co-product/waste | Resource lots with quality and integer/fixed-point amounts; waste is a first-class resource |
| 2 | equipment, tools, lines, transport | Asset identity with kind, capacity, status, health, location; transport assets carry movement capacity |
| 3 | energy production/storage/conversion/consumption | Energy resources plus battery/store state; conversion efficiencies in recipe flows |
| 4 | lifetime, wear, repair, replacement, retirement | asset_health + wear events + repair/scrap lifecycle; replacement as scrap + create |
| 5 | precision, quality, yield, compatibility | lot/asset quality, accepted_qualities, yield_fraction, design compatibility constraints |
| 6 | capacity, throughput, queue, transport, lead time | capacity_required + occupancy intervals; queue/transport/lead-time fields to be added |
| 7 | process knowledge, design, validation status | versioned Design records (Design->Prototype->Production->Validation->Deployment->Observation->Revision) |
| 8 | land, space, infrastructure | bounded site/space capacities attached to processes/assets (to be added) |
| 9 | renewable/non-renewable resources | resource class + regeneration rate + finite stock; renewable input is an explicitly declared boundary flow |
| 10 | external dependency and boundary input | declared boundary flows with limits and interruption scenarios; never hidden resupply |
| 11 | partial observation / uncertainty | declared observation mask/noise model; planner sees only observed state; uncertainty must not be used as free supply |
| 12 | production authorization, safety, budget | capability/identity authorization, safety constraints and resource budgets preserved across transitions |

## Core technical contract

- Processes are a typed directed hypergraph: multi-input, multi-output,
  alternative recipes, equipment outputs that become later inputs/capability
  providers, and equipment capability/health changes over time.
- Amounts use integer/fixed-point or rational arithmetic for core conservation
  checks; any floating-point path declares an error bound and rounding rule.
- Every state change is produced by the canonical engine; checkpoint/resume,
  journal and replay share the same state schema. No second production state is
  maintained.
- Mandatory invariants (fail-closed, replayable counterexample):
  material balance, energy balance, inventory non-negativity, capacity
  admissibility, asset identity uniqueness, capability causality, temporal
  causality, authorization preservation, no double counting, no unaccounted
  external input.

## Versioning and migration

Model schema, contract and evidence formats are versioned. Historical ICCR-II
models remain readable through the frozen v11->v12 and phase21r migration
paths. ICCR-III extensions default off; enabling them is explicit in the model
and certificate digest. Any semantic change to canonical code issues a successor
certificate binding source revision, model version, predecessor, inputs, config,
seeds, commands, exit codes, evidence hashes, claims, limitations and unresolved
cases.

## Open design work (not yet claimed)

The v0.1 table is a contract target, not evidence of implementation. Gate 1
must implement and test each missing dimension and invariant; until then
ICCR-III remains `PARTIALLY ESTABLISHED` / `NOT_STARTED`.
