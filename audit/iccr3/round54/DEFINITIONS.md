# Sustained operation: definitions, lemmas and what a certificate proves

Contract for `crates/poie-evolution/src/sustain.rs` and its independent check
`audit/iccr3/reference/sustain_ref.py`. Kernel semantics: `MODEL-SPEC.md`.

## 1. Schedules and the property

A *calm* world has no disturbance still to come. A *schedule* is a finite or
infinite sequence of moves: `wait` (one tick passes) or `start` (one job, its
machines named by rank, i.e. by their place in the order of asset ids). A
refused move ends a schedule. `U(σ)` is the number of pieces exported along σ.

> A world is **sustainable** if some infinite schedule exports infinitely many
> pieces, and **unsustainable** if every schedule exports finitely many.

This is a property of all schedules. No planner appears in it, and no finite
run decides it either way (section 6, cases `deep` and `idle`).

Other commands add nothing in the worlds analysed (argued, not tested):
`advance(to)` equals `to - now` waits, because accrual is capped addition at a
rate that changes only at events; an `order` that starts is a `start` at the
tick it is served and one that never starts has no effect on jobs; `ship`
needs a road and `research` a research recipe, which plain worlds lack. For
other worlds the search below is simply incomplete, and says `UNDECIDED`.

## 2. Shape

The *shape* of a state keeps: the clock modulo the least common multiple of
the ageing epoch and all budget periods; per site energy, reserves, yield
carries, budget meters, conditions with their remaining time, and each stock
as its first-in-first-out sequence of (quantity, grade) with neighbours of one
grade merged; assets in id order with kind, design, site, status, health,
maximum health, precision and mass; jobs in id order with recipe, remaining
time, machines by rank, masses and input grade; shipments, orders and designs
likewise. It drops the clock itself, all ids, lot origins, the makers and
generation of an asset, job start times, waste and every ledger.

**Lemma 1 (invariance).** In a calm world, two states of one shape accept the
same moves, export the same, and reach states of one shape.
*Argument.* Every dropped field is written and never read by a transition
(`generation` is read only by a disturbance; checked by search of
`kernel.rs`), ids are compared only for order, and time enters only as
differences and modulo the periods kept. *Tested* by `sustain lemmas`: each
time a search reaches a known shape by another route it compares all
successors of the two states.

## 3. Plain worlds

A world is *plain* if it has one site, no roads, no disturbances, no budgets,
no infrastructure, no design axes, no research or validation recipe, every
kind takes room, every recipe uses a tool, no recipe shifts grades or caps
them below 1000, and all initial stock and machines have grade 1000. Then
every lot and machine has grade 1000 for ever (induction over completions),
so a stock is a number, and what is left of a shape has finitely many values:
machines are bounded by floor space, jobs by machine slots, energy and
reserves by their capacities, health by life.

**Lemma 2 (monotonicity).** In a plain world, if two states differ only in
that the second has at least as much of every stock, every move accepted in
the first is accepted in the second, exports the same, and the results again
differ by exactly those stocks.
*Argument.* Stock is read only by `start`, as "at least n". *Tested* by
`sustain lemmas` on every shape it visits.

Lemma 2 is false outside plain worlds: case `graded`.

## 4. Certificates

**Theorem A (exact lasso; any calm world).** If a prefix followed by a cycle
is accepted, the cycle exports at least one piece and ends in the shape it
began in, the world is sustainable. *Proof.* By Lemma 1 the cycle is accepted
again from its end, exports the same and returns again; induct.
The state itself does not return: clock, ids, waste, ledgers and lineage
grow without bound.

**Theorem B (dominating lasso; plain worlds).** As A, but the cycle may end
with more of some stocks and the same shape otherwise. *Proof.* Lemmas 1
and 2, induction. Each lap adds the same amounts: stocks grow without bound.

**Theorem C (refutation; plain worlds).** Fix k above every initial stock.
Replace any stock that reaches k by "any amount", which stays so. Finitely
many shapes are then reachable. If no cycle among them contains an exporting
move, the world is unsustainable, and no schedule exports more than the
largest total along a path (`most_units`); if no shape was saturated that
number is attained. *Proof.* Relate a real state to a saturated one when all
else is equal and every unsaturated stock agrees. By Lemma 2 each real move is
matched, so every real schedule is a path of the finite graph with the same
exports. An infinite path with infinitely many exporting moves repeats one,
which then lies on a cycle.

**Theorem D (closure; Round 48).** `closure.py`: a world whose service does
not survive the greatest fixed point of "has a lasting source of every input,
tool and energy" is unsustainable. It ignores quantities.

**Completeness (not relied on).** In a plain world an infinite exporting
schedule contains two states, the later with no less stock and the same shape
otherwise (Dickson's lemma), so a dominating lasso always exists. The search
does not always find it: `UNDECIDED` remains a possible answer.

A verdict is one of `SUSTAINABLE` (with a lasso the reference replays),
`UNSUSTAINABLE` (plain world; the reference rebuilds the graph) or
`UNDECIDED`. Lemmas 1 and 2 are argued and tested, not mechanically proven:
every verdict is conditional on them.

## 5. Measures

| Measure | Unit | Domain | Undefined when | Replay | Second implementation |
| --- | --- | --- | --- | --- | --- |
| `U(σ)` pieces exported by a schedule | pieces | integers >= 0 | never | `sustain endure` | `sustain_ref.py endure` |
| verdict | — | three values | never (`UNDECIDED` is a value) | `sustain analyse` | `sustain_ref.py analyse` |
| `most_units`: bound on `U` over all schedules of an unsustainable world | pieces | integers >= 0 | world not refuted | `sustain analyse` | same graph rebuilt |
| lap rate = pieces per lap / ticks per lap | pieces per tick | rationals > 0 | no lasso; a cycle exporting nothing is rejected, and a cycle that exports contains a `wait`, so the denominator is at least 1 | `sustain check` | `sustain_ref.py check` |
| growth per lap | pieces per stock | integers >= 0 | no lasso | `sustain check` | `sustain_ref.py check` |
| critical life `L*`: least scanned life with `SUSTAINABLE`, other parameters fixed | health points | the scanned lives | reported as "none" if no scanned life is sustainable, "<= lowest" if the lowest is, and as an interval if an `UNDECIDED` lies below the first `SUSTAINABLE` | `round54.sh` | `score54.py` over reference-checked verdicts |

The lap rate of a lasso is a rate some schedule achieves, not the best one.
`L*` describes the scanned family only; it is the least sustainable life in
general only if sustainability is monotone in life, which is hypothesis H1 of
Round 54, not a theorem.

## 6. Counterexamples (each is a world in `sustain::worlds("cases")`)

| Statement | Why it fails | Case |
| --- | --- | --- |
| closed (Theorem D) => sustainable | quantities: the machine dies before its successor works | any refuted world of the grid with a seeping reserve |
| sustainable => an exact lasso exists | slag nothing consumes grows on every lap that digs, and every exporting lap must dig | `slag` |
| more stock, same shape otherwise => repeatable (outside plain worlds) | the cycle draws the good ore first and leaves poorer ore behind | `graded` |
| serves for N ticks => sustainable, for any N | a deep reserve that does not seep back | `deep` |
| a schedule stops serving => unsustainable | waiting until the only machine has died | `idle` |
| not refuted at one k => sustainable | at a smaller k the same world is `UNDECIDED` | `hoard` at k = 8 and k = 12 |

## 7. Not claimed

Nothing here concerns worlds with disturbances still to come, the machine
shop, the process plant, federations, or any physical plant. A lasso is a
schedule that exists, not what a planner does. Refutation covers plain worlds
only. The bound of UNBOUNDED OPEN-ENDED EVOLUTION, GENERAL INFINITE-STATE
SUSTAINABILITY and the other declared boundaries is unchanged.
