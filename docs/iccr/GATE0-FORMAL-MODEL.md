# ICCR Gate 0 — Formal Model

Status: DRAFT, scoped to the implemented Gate 1/2 slice (`crates/poie-iccr`).
This document fixes terminology and the separation between graph reachability,
execution feasibility and long-term sustainability. Proofs are relative to the
definitions below; no physical-world claim is made.

## 1. Production hypergraph

A production hypergraph is

```text
H = (R, E, Π, I0)
```

- `R` finite set of typed resources (materials, intermediates, energy, waste).
- `E` finite set of equipment types; each `e ∈ E` has capability set `cap(e)`.
- `Π` finite set of recipes. A recipe `π` has
  `In(π) ⊆ R × Q≥0`, `Out(π) ⊆ R × Q≥0`, optional equipment outputs
  `OutE(π) ⊆ E × N`, required capabilities `Cap(π) ⊆ ⋃cap(E)`, required
  equipment types `Eq(π) ⊆ E`, duration `τ(π) > 0`, energy `ε(π) ≥ 0`,
  and a verification flag.
- `I0 : R → Q≥0` initial inventory; `S0` initial equipment instances with
  health `h ∈ [0,1]` and verified flag.

Equipment instance `i = (kind, h, verified)`. Capability set of a state is

```text
C(S) = ⋃ { cap(e) | instance of e is verified and h ≥ min_health(e) }
```

Equipment types become *available* only through a verified instance. A
manufactured but unverified instance does not contribute capability.

## 2. Structural closure (graph reachability)

Define `Struct(H)` as the least set `X ⊆ R ∪ E` such that:

1. `I0(r) > 0 ⇒ r ∈ X`; every verified healthy instance's type is in `X`;
2. if `π` has `Cap(π) ⊆ C(S0)`, `Eq(π) ⊆ X ∩ E`, and every `r ∈ In(π)` is in
   `X ∩ R` (or has `I0(r) > 0`), then every output resource of `π` and every
   `OutE(π)` type is in `X`.

`Struct(H)` is a least fixed point of a monotone operator. Consequently:

**P1 (cycles without bootstrap are empty).** If two recipes only produce `a`
from `b` and `b` from `a`, and `I0(a)=I0(b)=0`, then neither `a` nor `b` is in
`Struct(H)`. *Proof:* the empty set is a pre-fixed point, so the least fixed
point is empty on `{a,b}`; induction over the construction sequence cannot add
them first. This prevents graph cycles from fabricating capability.

## 3. Executable closure (resource and time feasibility)

An execution is a finite timed sequence of recipe firings starting from `S0`.
A firing of `π` at time `t` is legal iff:

- required capabilities and equipment types are available at `t`;
- inventory covers `In(π)` at `t` (no negative inventory);
- exclusive equipment is not double-booked over `[t, t+τ(π))`;
- energy and wear constraints hold;
- after `τ(π)`, `Out(π)` and `OutE(π)` are added; equipment health is reduced by
  wear; manufactured equipment starts unverified unless the recipe/commissioning
  step verifies it.

`Exec(H)` is the set of states reachable by legal executions.

**P2 (structural closure over-approximates executable closure).** Every
resource/type that appears in a reachable state is in `Struct(H)`. *Proof:*
induction over firings; each required capability/equipment/input is in the
corresponding structural set by induction, so the recipe is structurally
enabled and its outputs are in `Struct(H)`.

**P3 (structural closure is not complete for executability).** Counterexample:
`I0(ore)=1`, recipe `π` needs `3 ore` and outputs `steel`. `steel ∈ Struct(H)`
but no legal firing exists; `Exec(H)` cannot produce steel. Therefore structural
reachability must never be reported as executable capability.

## 4. Minimal bootstrap and Pareto sets

Given a target capability set `G`, a bootstrap `B ⊆ R ∪ E` is a set of external
initial resources/equipment such that `G ⊆ Cap(Exec(H[I0 ∪ B]))`. `B` is minimal
if no proper subset is a bootstrap. Distinct minimal bootstraps may be
incomparable under inclusion:

**P4.** There exist networks with two minimal bootstraps `{lathe}` and
`{mill, bar-stock}` neither contained in the other. *Construction:* one route
needs turning capability; another route needs milling plus bar stock; each
route alone unlocks the same target. Therefore the solver must return a Pareto
set (or an explicit search frontier), not one arbitrary minimum.

## 5. Recursive production and self-repair

A type `e` is *self-producible* if some recipe in `Struct(H)` outputs `e` and
every input is producible from `I0` without external replenishment. A
capability is *self-repairable* if a recipe can restore an instance of a type
providing it using only internally producible resources. Equipment replacement
counts only after manufacturing, installation, commissioning and verification;
`verified_on_completion=false` leaves the new instance outside `C(S)`.

## 6. Finite-horizon self-maintenance vs sustainability

For horizon `T`, a policy `σ` is *T-maintaining* for a service/capability set
`G` if along the execution it keeps required services above their thresholds
and never lets inventory, energy or health become negative.

**P5 (finite-horizon success does not imply sustainability).** Counterexample:
a stock of one consumable supports exactly `T` periods; a policy succeeds for
horizon `T` and fails at `T+1` when the stock reaches zero. Thus a successful
finite simulation must be reported as `T-MAINTAINING`, never as sustainable.

A state is *sustainable* for `G` if there exists an infinite legal execution
keeping `G`; a sufficient certificate used by ICCR is a *state cycle*: a state
`s` and a nonempty legal firing sequence returning to `s` with all conserved
quantities and health constraints satisfied, plus an inductive invariant
preserved by the cycle. Cycle detection is a sufficient condition, not a
complete decision procedure.

## 7. Net industrial expansion

For the same initial state, service constraints and evaluation horizon,
compare expanded policy `σ⁺` against a non-expanding baseline `σ0`:

```text
NetGain(σ⁺, σ0) = Δ capability/throughput
                - material/energy consumed
                - construction/commissioning cost
                - opportunity cost of occupied equipment
                - added maintenance burden
                - depreciation/health degradation
                - new external dependencies
```

**P6.** Equipment count increase with inventory drawdown and lower service can
have negative net gain. Counterexample: build one extra press by consuming
maintenance stock; the press raises nominal equipment count but the system
loses a service capability later in the same horizon. ICCR must report gained
and lost capabilities, resource consumption and maintenance burden separately;
equipment count alone is not evidence of expansion.

## 8. Explicit non-claims

This model does not establish: general replanning validity, arbitrary task-graph
validity, autonomous authorization, distributed exactly-once, full cross-model
validity, physical correctness, or industrial safety certification. Structural
closure is not executable capability; finitely simulated maintenance is not
infinite sustainability; equipment counts are not net capability.
