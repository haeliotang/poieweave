# ICCR-III Round 50 Report

**PASS** (S1–S7); H1 supported. Results are in `results/`;
`reference/round50.sh` reproduces them in a few minutes. `SHA256SUMS` lists the
digests of the full answers, schedules and tables, which are not stored.

- **S1.** 200 problems, 19,808 seeds, all decided. The kernel search and the
  oracle agree on every finding and every earliest start-up time.
- **S2.** All 1,454 working seeds have a schedule that the reference executor
  runs to the goal at the claimed tick.
- **S3.** 87 problems have a proven minimal seed, 99 cannot be started by the
  deadline with anything on offer, 14 cannot be started at all. In 23 problems
  the six measures conflict and leave more than one Pareto-optimal seed; in 27
  there are several irreducible ways to begin.
- **S4.** 400 parts were removed from irreducible seeds, 21 of them know-how.
  No old schedule survived and no other exists.
- **S5.** Stopped after 200 states, the search left 1,989 seeds undecided; 461 of
  them do work. None was called infeasible and no claim it kept was wrong.
- **S6.** All eight outcomes occur.
- **S7, H1.** 61 accidents in 23 problems. Seeds chosen to tolerate a loss on
  delivery got through 77% of accidents during start-up, the cheapest seeds 48%;
  better in 8 problems, worse in none, equal in 15 (p = 0.004). Tolerance on
  delivery is no guarantee later: material already in the lost machine is gone
  and the deadline does not move. 21 trials ended `UNRESOLVED`.

## Gate 2

| criterion | evidence |
|---|---|
| >= 100 exhaustively solvable instances | 200 |
| independent exact solver agrees on optimum and classification | S1, S3 |
| executable witness for every success | S2 |
| independent minimality evidence | the oracle refutes every better seed (S1, S3) |
| 8 outcomes distinguished, timeout is not infeasible | S5, S6 |
| counterfactual removal | S4, S7 |

Gate 2 is claimed **for small workshops on the successor kernel**: one site, four
machine kinds, up to about 200 combinations, deadlines of 5–9 ticks. Limits:

- Seeds and schedules are enumerated; nothing here scales to a real plant.
- `UNRESOLVED` rests on the kernel search alone; the reference confirms that the
  goal was missed, not that no other continuation existed.
- Both solvers have the same author. They share no code and differ in dynamics,
  decision moments and search order, but a misreading of the specification
  common to both would show only against the reference executor.
