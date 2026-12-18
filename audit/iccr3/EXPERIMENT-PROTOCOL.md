# ICCR-III Experiment Protocol

1. **Baseline and immutability.** Every experiment records the git commit, model
   version, certificate predecessor/head, input SHA-256, random seeds, exact
   command, exit code and evidence directory. Historical ICCR/ICCR-II artifacts
   under `audit/iccr2` and certificates v1-v57 are never edited; corrections are
   issued as successor evidence and, where canonical source changes, a successor
   certificate.
2. **Pre-registration.** Hypothesis, instance generator, held-out split, metrics,
   thresholds and stopping rules are committed before running the scored slice.
   Held-out targets are generated from a frozen seed disjoint from tuning seeds
   and cannot be read by the candidate generator.
3. **Seeds and pairing.** Seed sets are fixed in advance and never filtered after
   observing outcomes. Comparative strategy experiments pair all strategies on
   the same seed, initial state, budget and disturbance stream.
4. **Failures.** Crashes, invalid candidates, conservation violations,
   infeasibility, SEARCH_LIMIT and negative performance results are retained in
   the machine-readable report. SEARCH_LIMIT is never reported as infeasible.
5. **Verification.** Every claimed execution witness must be run through the
   canonical engine and an independent Python verifier. Exact small instances
   are cross-checked against an independent solver. Randomised cases use
   pre-declared deterministic semantics, or a declared legal-trace equivalence
   relation when multiple schedules are valid.
6. **Invariants.** Material/energy balance, inventory non-negativity, capacity
   admissibility, asset uniqueness, capability/temporal causality, authorization
   preservation, no double counting and no unaccounted external input are checked
   fail-closed with a replayable counterexample on first violation.
7. **Metrics.** Every metric has a mathematical definition, unit, applicable
   domain, zero-denominator rule, counterexample, replay command and independent
   implementation comparison. Finite-horizon survival is labelled bounded.
8. **Reduction and replay.** Any failing or non-equivalent case has a reducer and
   a standalone replay command; the reduced witness is committed or
   content-addressed in the failure corpus.
9. **CI gates.** `check-all.sh`, dedicated ICCR-III CI, full test suites, main
   CI, historical regression, certificate verification and detached clean
   `check-all` must pass on the merged commit before a round is reported.
