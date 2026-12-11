# ICCR-II Gate 1 — Native Asset Creation (first slice)

Status: PARTIAL. Native creation now happens inside the canonical engine's step
completion path for explicit repair groups. Full lifecycle, checkpoint dedup and
commissioning-driven capability registration remain NOT ESTABLISHED.

## Implemented

- `CreatesAssetDoc` on `ProcessDoc` (`creates_asset` array, serde default) with
  `kind`, `count`, `provides`, `capability_verification`, `status_evidence`.
- `Model.asset_creations` normalized map; validation of slugs, counts and
  capability-verification consistency.
- Native engine entry `run_engine_with_repair_group_native` returns
  `NativeEngineOutcome { outcome, created_assets }`.
- At step completion the engine inserts a fresh asset with a deterministic id
  `created-<process>-p<plan>-s<step>-<spec>-<count>`, status `Unknown`, origin
  evidence, provides and verification meta, and records the creation.
- Material/energy consumption remains the process's existing transaction; no
  free creation.
- Uncommissioned created assets have status `Unknown` and are excluded from
  usable capability by canonical status checks once enforcement lands.

## Not implemented yet

```text
commissioning / inspection status transitions           NOT ESTABLISHED
created-asset identity persisted in checkpoint/resume   NOT ESTABLISHED
duplicate-safe creation across crash/resume             NOT ESTABLISHED
scheduler visibility of newly created assets            NOT ESTABLISHED
native capability enforcement                           NOT ESTABLISHED
```

The engine currently discards creations on the resume replay path; this is an
explicit limitation, not hidden.
