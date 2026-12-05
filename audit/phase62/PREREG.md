# Poieweave P62 — Controlled Crash-Point Bundle Audit

Baseline `973eb10f`.

```text
consistent commit                              VERIFIED
stage without intent                           VERIFIED (pending, fail closed)
bundle without checkpoint                      VERIFIED (bundle-only)
differing checkpoint                           VERIFIED (mismatch)
real hardware power-loss durability            BLOCKED (environment)
```

Controlled fault injection only; no hardware power-loss claim.
