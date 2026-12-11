# ICCR-II Phase 3 Report — Creation Persistence and Commissioning

Baseline `4dfcaf14`.

- Creation transactions now append `asset_created` entries to the canonical
  execution trace (id, kind, originating process, provided capabilities). Trace
  entries are included in checkpoint trace history.
- `rehydrate_created_assets` rebuilds created assets from the trace with
  deterministic ids; repeat calls report zero restores (idempotent).
- Resume path rehydrates created assets from checkpoint trace before replay.
- Added ontology/engine commissioning: process `commissions = [kind]` transitions
  matching `Unknown` created assets to `Available`, records a commissioned-asset
  event and registers providers only at commissioning.
- `NativeEngineOutcome.commissioned_assets` exposes the transition.
- Tests: rehydration idempotence; commissioning Unknown -> Available.

## Honest limitations

- A full crash/resume execution-equivalence test is not yet present.
- The scheduler still cannot place newly created assets in subsequent tasks in
  the same run; capability enforcement does not yet reject tasks based on
  created/commissioned state independent of the planner.
