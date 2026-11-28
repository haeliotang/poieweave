# N26 / N27 Revalidation

Frozen N26 certificate and evidence are not modified. The following acceptance
paths were re-read:

1. `resume_engine_with_durable_authorization` claimed the ledger **before**
   `resume_engine_with_authorization` ran its certificate/schedule/resource
   checks. A valid signature with an illegal schedule therefore created a
   `.claim` file while the execution was rejected.
2. `resume_engine_with_authorization` consumed the in-memory authorization
   registry before execution, so a preflight simulation would block the real
   execution.
3. `commit_id` wrote a `.tmp`, renamed it, but did not fsync the file or the
   directory.
4. The ledger had no explicit `FAILED_CLOSED` state; a crash after claim was
   indistinguishable from an in-progress claim in the returned enum.
5. Plain resume and durable resume could diverge: plain consumed the registry,
   durable claimed the file, and both before all preflight checks completed.

Reproduction witness: `canonical/preflight-witness.json`.
