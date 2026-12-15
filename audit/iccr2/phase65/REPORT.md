# ICCR-II Phase 65 Report — Legacy Checkpoint Envelope Migration

Baseline `ef485401`.

- Added `checkpoint_compat`: migrates a declared legacy `v11` checkpoint
  envelope (identical payload layout) to the current `v12` envelope while
  preserving `checkpoint.state_hash`; unknown schemas and malformed legacy
  envelopes are rejected.
- Tests: current loader rejects the v11 envelope; migration produces v12;
  trusted-file verification and load succeed with the same commitment and failed
  robot status; unknown schema rejected.
- Migration of actual historical v11 payloads with differing field layouts
  remains NOT ESTABLISHED.
- No engine change; v54 remains chain head.
