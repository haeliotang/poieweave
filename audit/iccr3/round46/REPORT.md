# ICCR-III Round 46 — Report

Verdict against [PREREG.md](PREREG.md): **PASS**, all 9 checks, first and only
scored run ([score](results/score.json)). Gate 5's numeric thresholds are met;
the gate stays PARTIAL for the reasons at the end.

| Measure | Result |
|---|---|
| Goals | 360: 198 solvable, 68 infeasible, 94 undecided by the oracle |
| Novel goals the oracle could solve | 126, all executed to completion |
| Undecided goals | 61 of 94 solved |
| Infeasible goals claimed as solved | 0 of 68 |
| Forged plans accepted | 0 of 1,295, by either executor |
| Same planner, documented recipes only | 83 solved, none of them novel |
| Classes of solved goals | A 45, B 193, C 9, D 12 |
| Search | median 320 nodes and 20 simulated schedules; worst 19,622 and 889 |

**Optimality.** Of 194 plans that build nothing, the median and the 90th
percentile use exactly the least energy the oracle proves possible with the
existing machines; the worst uses 10.6% more. Against the bound over *all* plans
the median gap is 40%, but that bound gives new machines away nearly free, so
it says little.

**Experiments mattered.** In 12 goals a validation experiment refuted a declared
gain and the planner reached the goal by revising. The planner sees a gain only
after paying for research, prototype and test.

## Reading the 100%

The solvable label needs a witness from the oracle, whose scheduler is simpler
than the planner's, so the label leans towards goals that are not the hardest.
The fairer figure is 259 solved of the 292 not proven infeasible (89%); 33
remain open, 32 of them at the planner's search limit. On infeasible goals the
planner often (35 of 68) stops at that limit instead of concluding.

## Limits, and why the gate stays PARTIAL

- One network schema with random crafts, quantities and shortages, written by
  the author of the planner. Held-out seeds are not held-out industries.
- No disturbances during these runs; plans are at most a few dozen jobs.
- The planner's list of obstacles counts search branches. It names the kind of
  shortage, not a verified root cause.
- D means tested in this model. No physical law or real process is discovered.
