# Independent Outcome Contract

`oracle.py` computes the expected outcome from the contract before execution:

- task start/end from checkpoint, durations, serial/parallel resource policy;
- completed tasks are those whose end <= failure time;
- restoration only when every task completed and no interruption;
- pre-start failure invalidates the plan without executing;

Held-out ledger stores input, reference expected, model actual, differences and
classification (`ACCEPTED` / `REJECTED` / `UNRESOLVED`). Expected never reads the
actual output.
