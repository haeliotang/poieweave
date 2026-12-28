# ICCR-III Round 55 — The Negative Control of Round 54, Corrected (Gate 8)

**Verdict: PASS.** Registered in `PREREG.md` (commit `5d1aab6f`) before
`score55.py` was run; reproduce with `audit/iccr3/reference/round55.sh DIR`.
It re-uses the 84 lassos committed by Round 54 and analyses no world anew.
Round 54 keeps its FAIL.

## Result

1,930 spoilt lassos were given to the kernel-side checker and to the
reference, each over 20 laps.

| Spoiling | Tried | Refused by both | Accepted by both | Disagreements |
| --- | --- | --- | --- | --- |
| one move of the cycle deleted | 1,678 | 1,670 | 8 | 0 |
| cycle replaced by waiting | 84 | 84 | 0 | 0 |
| one wait added to the prefix | 84 | 84 | 0 | 0 |
| cycle run twice | 84 | 0 | 84 | 0 |

Everything accepted by both closes for 20 laps with the same proof summary
on both sides (C3). Each of the 64 refuted worlds refuses a lasso borrowed
from a sustainable one (C7), and all 8 refuted worlds relabelled
`SUSTAINABLE` are caught by the reference (C8).

The 8 deletions that leave a valid lasso are the 8 found in Round 54: an idle
first tick in 8 lassos. No other move of any cycle is superfluous. I expected
a few dozen; the search returns tighter cycles than I assumed, but not always
tight ones.

## Limits

Two implementations by one author: an error both share stays invisible. The
spoilings are single edits; nothing is said about adversarial certificates
in general. No new world, verdict or boundary. Gate 8 stays PARTIAL.
