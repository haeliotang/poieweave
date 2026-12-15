# ICCR-II Phase 65 — Legacy Checkpoint Envelope Migration

Baseline `ef485401`.

Pre-registered acceptance:

```text
declared legacy v11 envelope rejected by current loader     REQUIRED
migration rewrites envelope to v12                          REQUIRED
commitment and failed-asset status preserved                REQUIRED
unknown checkpoint schema rejected                          REQUIRED
actual historical v11 payload migration                     NOT YET
```

Out of scope: migrating real historical payloads with differing field layouts.
