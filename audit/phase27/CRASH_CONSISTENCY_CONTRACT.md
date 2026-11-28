# Crash Consistency Contract

| crash point | durable state | next attempt |
|---|---|---|
| before claim | no file | may claim |
| after claim, before execute | CLAIMED | fail-closed |
| during execute | CLAIMED | fail-closed |
| after execute, before commit | CLAIMED | fail-closed |
| during commit temp write | CLAIMED or COMMITTED tmp | fail-closed unless rename completed |
| after commit | COMMITTED | blocked, no replay |

File and directory are fsynced at claim and commit boundaries.
