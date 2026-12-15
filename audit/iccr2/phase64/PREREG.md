# ICCR-II Phase 64 — Identity Token Enforcement in Canonical Steps

Baseline `53634948`.

Pre-registered acceptance:

```text
valid issuer-signed token authorizes capability use            REQUIRED
expired / tampered / revoked / unknown-issuer tokens block     REQUIRED
no registered tokens => legacy behavior unchanged              REQUIRED
external identity token contract shared with ontology          REQUIRED
production KMS / real trust anchors                            NOT YET
```

Out of scope: production key management, externally operated revocation feeds.
