# ICCR-III Round 55 — The Negative Control of Round 54, Corrected (Gate 8)

Registered before any run of `score55.py`. Reproduce with
`audit/iccr3/reference/round55.sh DIR`.

## Why

Round 54 failed its check S9, which required that a lasso with its first
cycle move dropped be refused. Eight such lassos are valid: the dropped move
was an idle tick. The control assumed something false. Round 54 keeps its
FAIL; this round asks the question the control should have asked: **do the
two implementations ever disagree about a spoilt certificate, and is
everything they accept a real proof?**

Nothing is analysed anew. The 84 lassos are those committed in
`round54/results`; the worlds are regenerated from `sustain::worlds`.

## What was already seen

Round 54: of 336 spoilt lassos (last move dropped, first move dropped, one
wait added to the prefix, cycle replaced by waiting) both sides refused 328
and accepted the same 8, all of them "first move dropped" where that move
was a wait. Deleting moves at other positions, running a cycle twice, 20
laps, and borrowing or forging for more than one world have not been tried.

## Scored

For each of the 84 lassos: every deletion of one move of the cycle (one
spoilt lasso per position), the cycle replaced by as many waits, one wait
added to the prefix, and the cycle run twice. Each is checked over 20 laps by
`poie-evolution sustain check` and by `sustain_ref.check`.

- **C1** all of them tried.
- **C2** the two implementations agree on every one: both accept or both
  refuse.
- **C3** whenever both accept, they return the same proof summary (kind,
  pieces and ticks per lap, growth) over 20 laps.
- **C4** a cycle of waiting is always refused.
- **C5** a cycle run twice is always accepted (it must be, by Theorem A).
- **C6** for every lasso at least one deletion is refused.
- **C7** each of the 64 refuted grid worlds is given the lasso of a
  sustainable one; the reference refuses all 64.
- **C8** the first 8 refuted worlds are relabelled `SUSTAINABLE` with a
  borrowed lasso and proof; the reference catches all 8.

Reported, not scored: how many deletions leave a valid lasso, and which
lassos contain a superfluous move. I expect a few dozen such deletions, all
of them waits.

## Limits

This measures agreement between two implementations by one author and their
sensitivity to these spoilings; an error both share stays invisible. It adds
no new world and no new verdict. Gate 8 stays PARTIAL.
