# Sustained operation beyond the workbench: two classes with certificates

Extends `../round54/DEFINITIONS.md` (schedules, shape, Lemmas 1 and 2,
Theorems A to D), whose definitions stand. Contract for
`crates/poie-evolution/src/{sustain,rate,renewal}.rs` and the independent
`audit/iccr3/reference/{sustain_ref,rate_ref}.py`.

Round 54 proved and refuted sustained operation for a workbench with one kind
of machine. Its Theorems B and C need *plain* worlds; the machine shop and the
process plant are not plain, because their recipes shift and cap grades. Two
classes follow that contain both.

## 1. Class I: production with countable stocks

### Countable stocks

A resource is **countable** if no design consumes it and one of these holds:

- every recipe that consumes it is *blind*: accepts any grade
  (`min_grade <= 0`) and yields the top grade whatever goes in
  (`grade_delta >= max_grade`), as smelting and recycling do; or
- every recipe that yields it always yields one grade c (computed as a least
  fixed point), and all of the stock is of grade c now.

**Lemma 2' (monotonicity).** In any calm world, if two states differ only in
that the second has at least as much of the countable stocks, every move
accepted in the first is accepted in the second and the results again differ
only so. *Argument.* A stock is read by `start` alone: for "at least n of
grade at least g", and for the lowest grade taken. For the first kind neither
answer matters to what comes out; the grade noted in the running job may
differ, and is read only for the grade of its product. For the second kind
every unit has grade c, also those yielded later. *Tested* by `sustain twin`.

**Theorem B' (dominating lasso).** Theorem B holds in every calm world for the
countable stocks. Proof as before with Lemma 2'.

### Drift

With a share q < 1 of good pieces a recipe yields floor((c + nq)) pieces and
carries the fraction c over to its next batch. Fractions of many recipes come
back together only after a very long time, if stocks are to be equal too.

**Theorem E (drifting lasso).** Let a cycle be accepted and export at least
one piece, end in the shape it began in but for the countable stocks and the
fractions carried for countable products and for exports, with no countable
stock smaller. Let every countable stock grow by at least the number of
recipes yielding it whose carried fraction fell. Then the world is
sustainable.

*Proof.* Consider the k-th lap at any point p of the cycle. The starts are the
same in every lap as long as all are accepted, so consumption up to p is the
same. A recipe that yields n(p) q up to p in a lap, and per lap N q = k_r + d_r
with k_r its whole pieces in lap one and d_r the change of its fraction
(|d_r| < 1), has yielded floor(c + j(k_r + d_r) + n(p) q) = j k_r +
floor(c + j d_r + n(p) q) up to p of lap j + 1. That is at least j k_r +
floor(c + n(p) q) if d_r >= 0, and at least that less j if d_r < 0, since
-j d_r < j. Summing over the recipes that yield a stock, the stock at p in lap
j + 1 is at least its value at p in lap one plus j (growth - number of falling
fractions) >= its value in lap one. So every start is accepted again (by
Lemma 2' nothing else depends on it), and the lap is complete. Exports per lap
average N q > 0 for the serving recipe: infinitely many. ∎

Fractions carried for machines (`build`) must return exactly: one machine more
is another shape.

**The condition is needed.** `round56.sh` finds cycles of the machine shop at
90 per cent good pieces in which no stock falls but one fraction does. They
run one lap and stop in the second for want of scrap or steel.

A Class I certificate is a schedule (prefix and cycle). Who finds it does not
matter. Here it is `renewal::search`, a scheduler that renews every machine of
the fleet once a round; it may fail where another would succeed.

## 2. Class II: worlds whose rates are bounded

**Domain:** calm worlds with one site and no design axes. Grades, budgets,
occupancy, minimum grades and precision may be present; the bound ignores
them, which can only make it larger.

Over the first T ticks of any schedule let x_r be the number of completions of
recipe r, a_k the machine-ticks machines of kind k were in service, g the
energy generated, m_k the health repairs gave back. Write q_r for the share of
good pieces, L, f, w for life, fatigue and ageing per epoch E, W_k for the
largest wear kind k can suffer in one use, n_k for the machines of kind k at
the start. Then, each up to a constant given by the start (`once`):

| Row | Constraint | once |
| --- | --- | --- |
| `stock/i` | consumed <= yielded | initial stock |
| `reserve/i` | extracted <= regeneration T | initial reserve |
| `energy` | used - released <= g | initial energy |
| `sun`, `generators` | g <= inflow T; g <= sum of generates_k a_k | 0 |
| `space` | sum of space_k a_k <= room T (room: the larger of floor space and what the first machines take) | 0 |
| `time/c` | duration x uses of capability c <= sum of slots_k a_k over kinds with c | 0 |
| `built/k` | commissioned <= built | 0 |
| `scrapped/k` | scrapped <= built | n_k |
| `health/k` | uses' wear + (w/E) a_k <= (L + s_k) built + m_k + s_k repairs | n_k (L + s_k) |
| `mended/k` | m_k <= min(restore, L - f) per repair | 0 |
| `mendable/k` | m_k <= G_k built, G_k = sum over j of min(restore, L - j f) | n_k G_k |
| `repairs/k` | repairs <= J_k built, J_k = number of repairs until f is all that is left | n_k J_k |

with s_k = max(W_k, w, 1) - 1 + w. The wear of a capability that several kinds
offer is left out, and the last two rows exist only where f > 0.

*Why s_k.* The last use before failure may cost more health than is left; the
kernel stops at zero. And a machine in service between two epochs does not
age. Each time in service a machine can thus use up to s_k more than the
health it has. It enters service once by commissioning, and again only by a
repair. A machine that failed before it was commissioned enters by repair,
which is why health is charged to `built` and not to commissioning. A first
version of these rows lacked s_k and charged commissioning. It was wrong, was
never registered, and is kept as control S10: real runs break it.

**Theorem F (rate bound).** Let y >= 0 be one multiplier per row such that, in
every column, y times the coefficients is at least the pieces that variable
exports. Then every schedule exports at most b T + b0 pieces in its first T
ticks, for all T, where b = y (bounds) and b0 = y (once). *Proof.* Add the
rows with weights y; variables are non-negative (weak duality).

**Corollary (refutation).** If b = 0, no schedule ever exports more than b0
pieces, and the world is unsustainable. Nothing here bounds stocks, so no
finite set of states is involved. This also covers worlds of reserves so deep
that Theorem C's graph could not be built.

A Class II certificate is y. `rate_ref.py` finds it with an exact simplex;
`poie-evolution sustain rate-check` rebuilds the rows from the specification
and verifies y in exact arithmetic of any size. The certificate also carries
rates that attain b, so b is the best these rows can prove.

The converse fails: b > 0 does not imply sustainable (section 4).

## 3. Measures

All are exact; "second" names the implementation that did not produce it.

| Measure | Unit | Domain | Undefined / zero denominator | Replay | Second |
| --- | --- | --- | --- | --- | --- |
| rate bound b | pieces per tick | rationals >= 0 | rows do not bound it: reported `null`; more than one site, design axes or a disturbance: refused | `rate_ref.py` | `sustain rate-check` |
| allowance b0 | pieces | rationals >= 0 | with b | `rate_ref.py` | `sustain rate-check` |
| lap rate = pieces in lap one / ticks per lap | pieces per tick | rationals > 0 | no lasso; a lap that exports takes at least one tick. For a drifting lasso it is the rate of lap one, within one piece per serving recipe and lap of the lasting rate | `sustain check` | `sustain_ref.py check` |
| growth, falling fractions | pieces, count per stock | integers >= 0 | no lasso | `sustain check` | `sustain_ref.py check` |
| verdict of a world | — | `SUSTAINABLE` (accepted lasso), `UNSUSTAINABLE` (accepted b = 0), `UNDECIDED` | never; both at once would refute the method and is check S5 | `round56.sh` | each side's certificate by the other |
| critical interval of life, other axis fixed: (largest refuted life, least sustained life) | per cent of the original life | the scanned values | an end is `null` if no scanned life is refuted, or sustained; the truth in between is unknown | `round56.sh` | from checked verdicts |

The measures of Round 54 (exports of a schedule, `most_units`, critical life
of the bench) keep their table there.

## 4. Counterexamples

| Statement | Why it fails | Where |
| --- | --- | --- |
| b > 0 => sustainable | rates are averages: a machine that lives long enough on average can still die before its successor works | 64 worlds of Round 54's grid |
| not refuted by a finite graph => sustainable | the reserve is only deep | `deep`: b = 0 |
| no stock fell => the cycle repeats | a carried fraction fell | the two careless cycles, section 1 |
| equal totals => equal stocks | the ore is poorer | `graded`; Round 54's checker missed it for cycles labelled `exact` |
| wear used <= life given | the last use may cost more than is left | control S10 |
| the scheduler finds no lasso => unsustainable | it is one scheduler; its silence is `UNDECIDED` | see the report's planes |

## 5. A defect in Round 54

`check` of Round 54 compared an `exact` cycle by stock totals, not by lots.
Outside plain worlds it could have accepted a false certificate. No verdict of
Rounds 54 or 55 used it there: all their exact lassos are of plain worlds or
of `rationed`, in which all lots have one grade. Both implementations now
compare every lot; both rounds reproduce byte for byte. S13 is the regression
check.

## 6. Limits

Lemmas 1, 2', and the reading of the kernel behind the rows of section 2, are
argued and tested, not mechanically proven. The two worlds are designs of one
author with parameters that were not measured anywhere. One site; no
disturbances. A sustained schedule is one that exists, not one that a planner
finds under uncertainty.
