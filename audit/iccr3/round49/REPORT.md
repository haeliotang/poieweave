# ICCR-III Round 49 Report

**PASS** (L1–L3; L4 is enforced by the CI jobs of rounds 44–48). Results are in
`results/`; `reference/round49.sh` reproduces them in about a minute.

- **L1.** 1000 random networks with infrastructure, budgets and orders: kernel
  and reference agree on every event, refusal and final state, and no invariant
  is violated. 27,756 orders were placed, 6,079 served, 4,463 withdrawn; the
  rest were still waiting when the runs ended.
- **L2.** 76 of 80 single-point changes to the reference are noticed; the four
  others are the ones argued equivalent beforehand. No false alarm.
- **L3.** All 200 interrupted journals recovered exactly, all 200 damaged ones
  were refused.

## Gate 1

| criterion | evidence |
|---|---|
| 12 state dimensions | MODEL-SPEC dimension table; `tests/kernel.rs`, `tests/limits.rs`; rounds 44–49 |
| typed directed hypergraph, equipment as output | recipes with several inputs, outputs and tools; ten generations of machines (round 44) |
| integer accounting | no floating point in the kernel; exact mass balance per recipe and per state |
| canonical engine only, durable and replayable | one journalled kernel; 200 + 200 random crashes (rounds 45, 49) |
| ten invariants, fail-closed, replayable counterexamples | corruption tests; 494 of 505 mutants noticed, the rest equivalent (rounds 45, 49); reduced counterexamples (round 45) |

Gate 1 is claimed **for the successor kernel only**. The legacy engine is frozen
and findings F11–F13 stay open there. Limits that remain:

- "Lines" are sets of assets, quality is one scalar grade, designs are known to
  all sites at once, and uncertainty means coarse health readings plus hidden
  futures and true gains, not noisy measurement.
- Kernel and reference share an author and a specification; the kernel is not
  covered by a certificate (Gate 13).
- A machine under repair or being scrapped still provides its infrastructure.
