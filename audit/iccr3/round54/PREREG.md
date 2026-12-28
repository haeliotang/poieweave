# ICCR-III Round 54 — Sustained Operation and Its Critical Conditions (Gate 8)

Registered before the grid below was analysed. Reproduce with
`audit/iccr3/reference/round54.sh DIR`; everything is computed by
`score54.py`. Definitions, lemmas and proofs: `DEFINITIONS.md` in this
directory, which is part of the registration.

## Question

Every earlier round ran a planner for a finite time and reported what
happened. None of that says whether a world *can* go on for ever. Can that be
proven or refuted, for worlds whose state never repeats, with certificates a
second implementation checks; and where exactly is the boundary?

## Method

`sustain::analyse` (Rust, on the kernel) and `sustain_ref.py` (Python, on the
reference executor; no shared code):

- a **lasso** is a schedule whose cycle exports and returns to its *shape*
  (Theorem A, any calm world) or, in a *plain* world, to that shape with no
  less stock (Theorem B). It proves `SUSTAINABLE`;
- in a plain world, stocks of k or more are counted as "any amount"; if the
  finitely many shapes then reachable contain no exporting cycle, the world is
  `UNSUSTAINABLE` and no schedule exports more than `most_units` (Theorem C);
- otherwise `UNDECIDED`.

The reference replays every lasso and rebuilds every graph, trying every job
on every machine without the kernel's shortcuts. k = 12 throughout.

## Worlds

`sustain::bench`: one kind of machine on a floor with two or three places. It
digs ore from a reserve of 4 that seeps back, builds its successor from
`mass` pieces of ore (2 ticks), tests it, scraps its predecessor (which
returns all but one piece) and serves customers one piece at a time. It ages
one point per tick and wears one per job; a machine in service generates one
unit of energy per tick into a store of 3.

**Grid, 144 worlds:** life 6–16 x mass 2–5 x seepage 1–2 on two places (88),
and life 6–12 on three places (56; beyond that the graphs are too large for
the reference to rebuild in reasonable time).

**Cases, 7 worlds**, each a counterexample named in `DEFINITIONS.md` §6:
`base`, `plain-twin`, `slag`, `graded`, `rationed`, `hoard`, `deep`.

## What was already seen

The method was built on ten grid points that are also in the scored grid
(life 7, 11, 15 x mass 3, 4 x seepage 1 on two places; life 7, 11 on three)
and on the cases. Seen there, at k = 12:

- life 7 is refuted with `most_units` 2; life 11 and 15 have exact lassos;
  mass and a third place made no difference; all ten are closed;
- `base`, `plain-twin`, `rationed`: exact lassos. `slag`: a dominating lasso
  gaining one slag per lap. `graded`: `UNDECIDED`. `hoard`: refuted with
  `most_units` 6, attained; `UNDECIDED` at k = 8;
- on `graded`, the twin's lasso passes one lap and is refused on the second;
- on `deep`, the base lasso runs 1,999 laps and 11,998 ticks, then stops;
- the two implementations agreed on every digest; the lemma tests found no
  violation in 317,588 pairs of states and 544,396 replays with more stock.

Three things were changed during development and are part of the method:

- A first `graded` world had an exact lasso, because scrapping a machine
  built of poor ore returned ore of grade 1000. That is how the kernel is
  specified (a recipe without inputs has input grade 1000); the case now
  degrades scrap as well. It is reported as a property of the model.
- `closure.py` looked for a service called `consume`; it now takes the name.
- Cycles through saturated shapes rarely replayed; cycles on which only
  stocks that nothing consumes are saturated are now tried first.

The other 134 grid worlds have not been analysed. Rounds 49 and 51 were
re-run on this code and are byte-identical; no kernel or planner code changed.
Rounds 48 and 53 use `closure.py`, whose default is unchanged; they were not
re-run locally and are reproduced in CI.

## Scored

Checks (all must hold for PASS):

- **S1** all 144 grid worlds and 6 cases analysed (`deep` is only run).
- **S2** the reference agrees on plainness, number of shapes and edges,
  saturated shapes, the digest of all shapes, verdict and `most_units` for
  every world, and accepts every lasso over 5 laps.
- **S3** every `SUSTAINABLE` carries a lasso and its proof summary; every
  `UNSUSTAINABLE` is a plain world with `most_units`.
- **S4** the lemma tests report no violation on all 150 worlds.
- **S5** no world that `closure.py` refutes is called `SUSTAINABLE`.
- **S6** the cases give the verdicts listed above, `hoard` is also refuted by
  closure, and the `slag` lasso is refused as an exact one by both sides.
- **S7** on `graded`, both implementations refuse the twin's lasso as a
  certificate; replayed regardless, lap 1 closes and both report the same
  later lap as refused; on the twin itself the lasso is accepted for 40 laps.
- **S8** on `deep` both implementations report the same run of more than
  10,000 ticks that then stops, and closure refutes the world; on `base`
  after 13 idle ticks no lap runs.
- **S9** every lasso with its last move dropped, its first cycle move
  dropped, or its cycle replaced by waiting is refused by both sides; with
  one wait added to the prefix both sides give the same answer; a lasso
  borrowed from another world is refused; a refuted world relabelled
  `SUSTAINABLE` is caught by the reference.

Hypotheses about the exact phase diagram, reported whichever way they fall
and not part of the verdict. A hypothesis holds if the grid contains no pair
of neighbouring worlds that violates it.

- **H1** a longer life never turns `SUSTAINABLE` into `UNSUSTAINABLE`.
- **H2** nor does faster seepage. **H3** nor a lighter machine. **H4** nor a
  third place.
- **H5** closure sees no boundary: all 144 worlds are closed.
- **H6** every grid world is decided.
- **H7** among refuted worlds, one more point of life never lowers
  `most_units`.
- **H8** the critical life lies between 8 and 11 for every mass, seepage and
  floor. (The ten points seen put it in 8–11 for masses 3 and 4 at seepage 1.)

I expect all eight to hold; H8 is the one I am least sure of, for mass 5.
Nothing is retried with other parameters or another k. If H1 fails, the
critical life is reported as the least sustainable life in the scan and not
as a threshold.

Reported: the critical life per mass, seepage and floor; counts of verdicts;
shapes explored; `most_units` of every refuted world; the lap rate of every
lasso (a rate that is achieved, not the best).

## Limits known in advance

Only toy worlds with one kind of machine: nothing is said about the machine
shop, the process plant or federations, whose graphs are far beyond this
search. Lemmas 1 and 2 are argued and tested, not mechanically proven, and
every verdict rests on them. Refutation needs a plain world, which excludes
grades, budgets, design, repair with several sites, and disturbances. The
lasso found is one schedule, not what any planner does. Both implementations
have one author. Gate 8 also asks for industrially meaningful classes; a
workbench renewing itself is a caricature of one. Gate 8 stays PARTIAL
whatever the outcome.
