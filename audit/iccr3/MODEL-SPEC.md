# ICCR-III Model Specification (v0.2)

v0.2 adds the implemented successor kernel (last section). The v0.1 text below
remains the target; where they differ, the last section states what exists.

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

# v0.2 — Successor kernel `poie.iccr3-world/1`

Implementation: `crates/poie-evolution`. Independent reference:
`audit/iccr3/reference/kernel_ref.py`, extended by `carrier_ref.py` and
`limits_ref.py`.

## Decision: a versioned successor instead of patching the legacy engine

The legacy engine is bound by source hash to certificates v1–v57 and to frozen
goldens. Rounds 8, 15 and 17 showed that repairing its resume, stock and energy
semantics in place breaks that evidence; rounds 18–29 therefore added wrappers
around it, which cannot supply wear, lineage or matter conservation. From v0.2:

- the legacy engine is frozen and only replays historical evidence;
- an ICCR-III world is owned by exactly one successor kernel, which holds its
  only production state. No state is shared or synchronised between engines;
- on the fragment both can express, their final inventories must be equal
  (`tests/legacy_conformance.rs`, 81 corpus witnesses).

This supersedes the v0.1 sentence that `poie_ontology::model::Model` stays the
single fact source: it does so for legacy models only. Findings F11–F13 are thus
absent from ICCR-III worlds but remain OPEN for the legacy engine.

## Semantics

Quantities are integers: grams, kJ, ticks, parts per million. There is no
floating point. Integer division rounds down unless stated.

**State.** Per site: stored energy, reserves, lots `(id, qty, grade, origin)`,
waste in grams, deliveries, temporary conditions, yield carries. Globally:
assets, jobs, shipments, designs, mass ledger. One counter issues all ids.

**Commands** are atomic; a refused command has no effect.

- `start(site, recipe, tools, target?, design?)`: one distinct tool per declared
  use, commissioned, present, capable, precise enough, with a free slot and not
  itself being worked on; recipe authorized at the site; space, energy, graded
  inputs (FIFO) and reserves sufficient. Inputs and energy are spent at start.
  Duration is `ceil(d*100/slowest speed)`, energy scales with the worst tool.
- `research`: as `start`, declaring design levels inside the kind's axes.
- `ship(legs)`: all legs depart or none; two opposite legs are a trade.
- `advance(to)`: at each instant, in order: accrue energy and renewables;
  expire conditions; disturbances; arrivals; completions by job id; ageing at
  epochs.

**Completion.** Good units are `floor(carry + n * yield)` with the fraction
carried to the next batch; all other mass becomes waste. Product grade is
`clamp(min(grade-setting tool precision, input grade) + delta, 0, max)`. Every
recipe must balance mass exactly or the world is refused.

**Assets.** A build yields an *uncommissioned* asset whose precision is the
product grade, whose makers are the tools used and whose generation is
`1 + min(generation of its makers)`; one old maker holds the number down. Use
and age lower health; at zero the asset fails and jobs using it abort, their
matter becoming waste. Repair restores health but permanently lowers the
maximum by `fatigue`, so every asset must eventually be replaced.

**Designs.** researched -> prototype -> validated -> deployed. The realised gain
of an axis is hidden from planners until validation measures it.

**Records.** The journal hash-chains `(previous, seq, command, events)` from the
specification hash. Checkpoints bind specification, chain and state digests.

**Energy carriers.** A resource may store `energy` per piece and a transform
recipe may state `releases`. The energy in outputs plus the release may not
exceed the energy in inputs plus the energy drawn, or the world is refused; a
recipe that charges a carrier may not use tools whose energy use a design can
lower. On completion the release, scaled by yield, enters the site's store as
far as there is room and is booked as `released`. The audit also bounds all
energy in stores, stocks and shipments by everything ever received. Both fields
are omitted when zero, so earlier worlds keep their hashes.

**Site limits.** A site may declare units of named *infrastructure* and every
available machine may `provide` more. A recipe `occupies` units from start to
end; a start that does not fit is refused. When a provider fails or is retired
the newest jobs holding a service that no longer suffices are aborted, one at a
time, services in name order, until the rest fits. A provider cannot be shipped
while running jobs need it. Safety limits are written the same way, as places
in a hazard zone. *Budgets* cap the energy used, a resource consumed or
extracted, or the starts of a recipe, per period or for ever. They are charged
when a job starts or a shipment leaves, never refunded, and nothing in a world
can raise them. New periods begin before disturbances of the same tick.

**Orders.** `order` puts a job with named machines in line; `cancel` withdraws
it. After everything else at each tick, waiting orders are tried oldest first;
one that cannot start keeps its machines from later orders, not from a direct
`start`. While any order waits, time passes tick by tick, so the outcome does
not depend on how `advance` is divided. All these fields are omitted when empty:
earlier worlds keep their hashes and traces.

**Federations.** Sites are places in one world. A member's planner is given its
own site, adjacent roads, shipments from and to it, and its neighbours' quotes
and orders, never another site's state. This is a modelling discipline inside
one process, not a security boundary or a network protocol.

**Seeds.** A seed problem is a bare site, components on offer (machines, stock,
energy, know-how) with prices, and a goal: stock to have and machines to have
*built there* by a deadline. Findings about one seed: `EXECUTABLY_REACHABLE` (a
schedule ran on the kernel), `STRUCTURALLY_REACHABLE` (not refuted by a
relaxation that ignores quantities and time; search undecided),
`INFEASIBLE_WITHIN_BOUND` (every schedule up to the deadline was tried),
`PROVEN_INFEASIBLE` (the relaxation fails, or the seed does not fit the site, so
no deadline helps). Verdicts about the best seed by one measure:
`PROVEN_MINIMAL` (it works and everything better was refuted), `FEASIBLE` (it
works, something better is undecided), the same two kinds of infeasibility for
the whole offer, `SEARCH_LIMIT` (nothing found before the limit, which says
nothing about feasibility), and `UNRESOLVED` (a plan existed but an unannounced
event ruined it, and no further plan meets the deadline).

**A second world (round 51).** `plant::process_plant` receives no energy: a
recipe with `releases` turns fuel into stored energy, never more than the fuel
holds. Its planner burns fuel when the store is under half and, under a
quarter, makes nothing but fuel. `Policy::exact_commissioning` makes the proof
of irrecoverability count a built machine only if it can be commissioned; it is
on for the plant and off for every earlier world, whose results it would move
(both proofs are sound, the exact one comes sooner). The proof still ignores
quantities, so it does not see a store too empty to make the first fuel.

**Holding back (round 52).** Under demand it cannot meet, a site that lives on
fuel would sell its last fuel and never start again. With `Policy::hold_back`
the service leaves the fuel buffer and the last quarter of the energy store
alone, and below that quarter no spare is built and no design developed. It is
on in the plant's technology tournament only.

**Federations of plants (round 53).** No member has sunlight; energy travels
as fuel. For members of a federation, burning fuel in a machine is not put off
for a repair or for energy reserved for another job, and refining one carrier
out of another does not count as charging. The closure proof counts energy
held in matter that is traceable to a renewing reserve as a lasting source.

**Sustained operation (round 54).** Whether a calm world can export for ever
is a property of all schedules. The *shape* of a state drops what the kernel
writes and never reads (the clock beyond its phase, ids beyond their order,
ledgers, waste, lineage). A schedule whose cycle exports and returns to its
shape proves it can; in a *plain* world (one site, one grade, no budgets,
designs or disturbances) so does one that returns with more stock, and a
finite graph in which stocks of k or more count as any amount, if it has no
exporting cycle, proves it cannot. Definitions, lemmas and proofs:
`round54/DEFINITIONS.md`. A recipe without inputs has input grade 1000, so
scrapping a machine returns material of grade 1000 whatever it was built of.

**Beyond plain worlds (round 56).** A stock is *countable* where grades cannot
matter; a cycle that returns with no less of the countable stocks proves
sustained operation in any calm world, also when carried fractions of good
pieces differ, if each stock gains a piece for every fraction that fell. For
one site without design axes, linear rows on rates bound what every schedule
exports; a bound of zero proves that none goes on. The rows allow for a
machine's last use costing more health than is left, which the kernel permits.
See `round56/DEFINITIONS.md`.

**Networks (round 57).** The rules are unchanged at 16,384 sites. What a world
must know all the time (who holds a machine, what stands at a site, what
happens next) comes from an index that is derived, never stored or hashed, and
checked by the invariants. Plans for networks say how much, not when; prices
of everything limited prove how soon at best. See `round57/DEFINITIONS.md`.

## Dimension status

| # | Dimension | v0.2 |
| --- | --- | --- |
| 1 | materials, co-products, waste | implemented |
| 2 | equipment, tools, transport | implemented; lines only as sets of assets |
| 3 | energy generation, storage, use | implemented; storage in tradable carriers since round 48 |
| 4 | wear, repair, replacement, retirement | implemented |
| 5 | precision, quality, yield | implemented; one scalar grade |
| 6 | capacity, queues, transport, lead time | implemented; queues in the kernel since round 49 |
| 7 | knowledge, designs, validation | implemented; designs are known to all sites |
| 8 | space, infrastructure | implemented; infrastructure since round 49 |
| 9 | renewable and finite reserves | implemented |
| 10 | external input | implemented as declared inflow limits |
| 11 | partial observation | health to a tenth of life; futures and true gains hidden; other sites hidden from federation members |
| 12 | authorization, safety, budgets | recipes, design space, occupancy limits and resource budgets |
