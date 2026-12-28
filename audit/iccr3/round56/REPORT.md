# ICCR-III Round 56 — What Sustains the Shop and the Plant (Gate 8)

**Verdict: PASS**, S1 to S13. Of the hypotheses H4 is **false**, the other
seven hold. Registered in `PREREG.md` (commit `39330f1b`) before any registered
world was run; reproduce with `audit/iccr3/reference/round56.sh DIR` (seven
minutes on six threads). Theorems and terms: `DEFINITIONS.md`.

## The two planes

`0`: no schedule goes on for ever (rate bound of zero, proven by the other
implementation). `S`: one does (a lasso both implementations replay). `.`:
unknown. Rows are machine life in per cent of the original design.

```text
plant: heat of the fuel, per cent        shop: good pieces, per cent
life 12 23 27 33 37 43 47 53 57 63 75 90   25 35 45 55 65 75 85 90 95 100
  5   0  0  0  0  0  0  0  0  0  0  0  0    0  0  0  0  0  0  0  0  0  0
  7   0  0  0  0  0  0  0  0  0  0  .  .    0  0  0  0  0  0  0  0  0  0
  9   0  0  0  0  0  0  0  0  .  .  .  .    0  0  0  0  0  0  0  .  .  .
 11   0  0  0  0  0  0  0  .  .  .  .  .    0  0  0  0  0  0  .  .  .  .
 13   0  0  0  0  0  0  .  .  .  .  .  .    0  0  0  0  0  .  .  .  .  .
 16   0  0  0  0  0  .  .  .  .  .  .  .    0  0  0  0  .  .  .  .  .  .
 19   0  0  0  0  0  .  .  .  .  .  .  .    0  0  0  .  .  .  .  .  .  .
 23   0  0  0  0  .  .  .  .  .  .  .  S    0  0  0  .  .  .  .  .  .  .
 27   0  0  0  0  .  .  .  .  .  .  S  S    0  0  0  .  .  .  .  .  .  .
 32   0  0  0  .  .  .  .  .  .  S  S  S    0  0  0  .  .  .  .  .  .  .
 37   0  0  0  .  .  .  .  .  S  S  S  S    0  0  .  .  .  .  .  .  .  S
 42   0  0  0  .  .  .  .  .  S  S  S  S    0  0  .  .  .  .  .  .  S  S
 48   0  0  0  .  .  .  .  S  S  S  S  S    0  0  .  .  .  .  S  .  .  S
 55   0  0  0  .  .  .  S  S  S  S  S  S    0  0  .  .  .  .  S  .  S  S
 65   0  0  0  .  .  .  S  S  S  S  S  S    0  0  .  .  .  .  S  .  .  S
 75   0  0  0  .  .  S  S  S  S  S  S  S    0  .  .  .  .  S  S  S  .  S
 90   0  0  .  .  .  S  S  S  S  S  S  S    0  .  .  .  .  S  S  S  S  S
```

| | Refuted | Sustained | Unknown |
| --- | --- | --- | --- |
| shop, 170 worlds | 66 | 19 | 85 |
| plant, 204 worlds | 84 | 45 | 75 |

- **Life is critical, and so are energy and material.** With fuel at 23 per
  cent of its heat no scanned life is enough for the plant; at 25 per cent
  good pieces none is enough for the shop. The needed life rises as either
  falls.
- **43 per cent of the worlds stay unknown.** For the shop without waste the
  critical life lies between 7 and 37 per cent, for the plant at heat 90
  between 5 and 23. The holes among the shop's `S` are failures of the
  scheduler, not findings: at 85 per cent it closes a cycle at life 48 and at
  90 per cent, with less waste, only at 75.
- **The lassos found are slow**: 0.3 to 1.8 per cent of the rate bound. The
  scheduler serves one batch a round. How near the bound a schedule can come
  was not studied.

## H4 was wrong

I expected every life to be refuted at 35 per cent good pieces, because it was
at 30 in the earlier scan. Lives 75 and 90 are not refuted there. The
scheduler sustains neither, so they are unknown.

## Checks

| Check | Result |
| --- | --- |
| Bounds proven by the implementation that did not compute them | 609 of 609, each attained |
| Spoilt bounds refused | 1,827 of 1,827 |
| Certificates of zero offered to sustained worlds, refused | 567 of 567 |
| Lassos with one proof on both sides, 3 laps | 64 of 64 (3 exact, 12 dominating, 49 drifting; laps of 4,000 to 468,000 ticks) |
| Worlds both refuted and sustained | 0 of 374 |
| `lean`: graphs rebuilt by the reference | 84 of 84, 132,847 shapes |
| Rows broken in 2,000,000 ticks of rough play (21,447,000 checks) and 1,280,000 ticks along lassos | 0 |
| The same rough play against rows without the last-use term | broken in 493 of 2,000 worlds |
| Twins with more of the countable stocks that stay alike | 192 of 192; with poor units of all stocks, 64 of 64 differ |

Nine of the eleven row families checked in rough play are met with equality
at some tick, so the check is not slack; `energy` and `scrapped` are not.

## The bound against the truth

For the small families every schedule was enumerated.

| Exact verdict | Bound zero | Bound positive |
| --- | --- | --- |
| `lean` unsustainable | 25 | 45 |
| `lean` sustainable | 0 | 14 |
| Round 54 unsustainable | 1 | 64 |
| Round 54 sustainable | 0 | 84 |

The bound never errs and often says nothing: it finds 26 of 135 unsustainable
small worlds. In `lean` the exact critical life is 10 for digs of 1 or 2 units
of energy, 12 for 3, 14 for 4, and none up to 14 for 5 or more; the bound
refutes only up to life 5, 6 or 7. So a `.` next to a `0` in the planes should
not be read as likely sustainable.

`deep`, which Round 54 could only run until it stopped (2,000 pieces), is now
refuted: no schedule exports more than 2,912 pieces, ever.

## Two errors found on the way

- **In Round 54's checker** (`DEFINITIONS.md`, section 5): exact cycles were
  compared by stock totals. Fixed on both sides; no verdict used it; Rounds 54
  and 55 reproduce byte for byte.
- **In the first rate rows**, before registration: they were false, because a
  machine's last use may cost more health than it has left. Reading the kernel
  found it, not a test; the row-by-row audit against real runs was then
  written to catch such errors, and does (S10).

## Gate 8

By the rule registered in advance its status becomes PASS **within this
scope**: a workbench, a machine shop and a process plant designed by one
author, one site, no disturbances, no design axes for refutation; both
implementations by that author; Lemmas 1 and 2' and the reading of the kernel
behind the rows argued and tested, not mechanically proven.

| Criterion | Where it is met |
| --- | --- |
| definitions, units, domain, zero denominator, counterexample, replay, second implementation for all metrics | `DEFINITIONS.md` 3 and 4, `../round54/DEFINITIONS.md` 5 and 6 |
| exact finite-state analysis | Rounds 54 and 55, `lean` |
| two infinite-state subclasses with machine-checkable certificates | Class I (lassos), Class II (dual bounds), on shop and plant |
| counterexamples for necessary and for sufficient conditions | `DEFINITIONS.md` 4 |
| no inference from finite simulation | no verdict rests on a run; `deep` ran 11,998 ticks and is refuted |

Not shown: that the unknown band can be closed, anything about federations,
disturbances or real plants. GENERAL INFINITE-STATE SUSTAINABILITY and the
other declared boundaries stay NOT ESTABLISHED.
