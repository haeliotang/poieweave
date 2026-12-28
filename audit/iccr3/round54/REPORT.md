# ICCR-III Round 54 — Sustained Operation and Its Critical Conditions (Gate 8)

**Verdict: FAIL as registered.** Eight of nine checks hold and all eight
hypotheses hold. Check S9 fails, and the fault is in the check, not in what
it checks; the verdict is not changed for that. Registered in `PREREG.md` and
`DEFINITIONS.md` (commit `ecc27d44`) before the grid was analysed; reproduce
with `audit/iccr3/reference/round54.sh DIR` (ten minutes on six cores).

## What failed

S9 demanded that a lasso with its first cycle move dropped be refused by both
implementations. For 8 of the 84 lassos both implementations *accept* it, and
rightly: the first move of those cycles is an idle tick the lap does not
need, and the shortened cycle closes for every lap replayed (for example 21
ticks per lap instead of 22). I had assumed, without proof, that a found
lasso contains no superfluous move. The two implementations gave the same
answer on all 336 spoilt lassos; 328 were refused by both, the borrowed lasso
was refused and the forged verdict was caught.

So no certificate was wrongly accepted, but the registered control did not
measure what it was meant to, and a search that returns cycles with idle
ticks returns lap rates below what the same lasso could show. Round 55
registers a corrected control on these same certificates.

## What holds

| Check | Result |
| --- | --- |
| S1 worlds analysed | 144 grid worlds, 6 cases |
| S2 reference | rebuilt all 151 graphs (3,168,343 shapes) with identical digests, verdicts and bounds; replayed all 84 lassos |
| S3 certificates | every verdict carries one |
| S4 lemma tests | no violation in 2,724,164 pairs of states of one shape and 5,087,960 replays with more stock |
| S5 closure | refutes no world called sustainable |
| S6 cases | as registered |
| S7 `graded` | both sides refuse the certificate; replayed regardless, lap 1 closes and lap 2 is refused |
| S8 `deep` | 1,999 laps, 2,000 pieces, 11,998 ticks, then the reserve is empty; closure refutes it |

## The boundary

Of 144 worlds, 80 are `SUSTAINABLE` (all by exact lassos) and 64
`UNSUSTAINABLE`; none is undecided. **The critical life is 10 for every
mass, seepage and floor scanned.** A machine that lives 9 ticks or fewer can
export 2 pieces (life 6–7) or 3 (life 8–9) over all schedules and no more;
one that lives 10 can go on for ever. `closure.py` calls all 144 closed: the
64 refuted worlds lack nothing in kind, only in time.

All eight hypotheses hold: no neighbouring pair violates monotonicity in
life, seepage, mass or floor (H1–H4); closure sees no boundary (H5); every
world is decided (H6); the bound of refuted worlds does not fall with life
(H7); the critical life lies in 8–11 (H8).

That the boundary does not move at all with mass, seepage or floor was not
predicted and limits what this family can teach: its one binding constraint
is whether a successor is working before its maker dies. Material and energy
are never critical here. A family in which they are is still to be built.

Lap rates of the lassos found: one piece per 6 ticks at life 12 and above on
light machines, one per 14 or 15 ticks near the boundary. These are rates
achieved, not best rates, and S9 shows they are not even tight for the
schedule found.

## Counterexamples (DEFINITIONS.md §6)

- closed but unsustainable: 64 grid worlds.
- sustainable without an exact lasso: `slag` (dominating lasso, one slag per
  lap; refused as an exact lasso by both sides).
- more stock is no proof outside plain worlds: `graded`.
- a long run is no proof: `deep`; a stopped run is no refutation: `base`
  after 13 idle ticks.
- undecided at k = 8, refuted at k = 12 with the bound attained (6): `hoard`.
- `graded` itself stays `UNDECIDED`: it is not plain, and the method has no
  refutation for it, although by hand it can serve only its initial stock.

## A property of the model found on the way

A recipe without inputs has input grade 1000. Scrapping a machine therefore
returns material of grade 1000 whatever the machine was built of: grade can
be laundered through a build-and-scrap loop. No earlier world scraps into a
graded input, so no earlier result depends on it. It is recorded in
`MODEL-SPEC.md` and not changed here.

## Limits

One toy family with one kind of machine; nothing about the machine shop, the
process plant or federations. Lemmas 1 and 2 are argued and tested, not
mechanically proven. Refutation needs a plain world. Both implementations
have one author. Gate 8 stays PARTIAL.
