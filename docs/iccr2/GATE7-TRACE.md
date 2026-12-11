# ICCR-II Gate 7 — Event Trace Cross-Check (first slice)

Status: PARTIAL. The independent Python reference now matches the canonical
execution trace for the three-generation scenario on:

- task firing order (`repair_completed.plans`);
- task group completion time;
- `asset_created` events: id and timestamp;
- created asset identity/status/lineage (prior phase);
- final `ore`/`steel` inventory.

Still not covered: per-task occupancy/release events, energy ledger equality,
failure/repair traces, resource release timing, random graphs, mutants.

Energy: process energy ledger and final electric-energy inventory are now
cross-checked for the single-process reference scenario.

Repair: independent reference now matches repaired asset id, status and
completion time for a canonical repair scenario.
