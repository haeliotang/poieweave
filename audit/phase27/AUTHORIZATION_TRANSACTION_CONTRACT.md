# Authorization Transaction Contract

```text
UNCONSUMED -> CLAIMED -> COMMITTED
                    \-> FAILED_CLOSED
```

- claim uses atomic `create_new` + file fsync + directory fsync;
- commit/fail-closed use a synced temp file + atomic rename + directory fsync;
- commit identity = execution_id | checkpoint_hash | proposal_hash | survived_s;
- 8 concurrent processes: exactly one `CLAIMED`;
- a claim without commit is fail-closed on restart; a second attempt cannot
  execute; COMMITTED and FAILED_CLOSED are terminal for this research ledger;
- this is not distributed exactly-once.
