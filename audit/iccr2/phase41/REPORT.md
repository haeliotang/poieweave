# ICCR-II Phase 41 Report — Continuous Stochastic Failure Replay

Baseline `0dc07a46`.

- Test `continuous_stochastic_failure_replay_is_deterministic_and_finite`:
  - 16 seeded random-chain graphs;
  - each canonical run carries two seeded faults (robot then bootstrap) at
    state-derived times;
  - every run terminates in `CompletedHorizon` or `Blocked` only;
  - replaying the same seed yields the same termination class and the same
    created-asset identities;
  - no duplicate creation and all final inventories finite/non-negative.
- Reliability probabilities and larger stochastic campaigns remain NOT
  ESTABLISHED.
- No engine change; v53 remains chain head.
