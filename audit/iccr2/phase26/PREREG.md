# ICCR-II Phase 26 — Capability Authorization Enforcement

Baseline `d30cd8e5`.

Pre-registered acceptance:

```text
capability authorization sidecar in shared Model            REQUIRED
valid authorization allows native step                      REQUIRED
expired authorization blocks step                           REQUIRED
kind-scoped authorization covers natively created asset     REQUIRED
missing kind authorization blocks use of created capability REQUIRED
all enforcement inside canonical step transaction            REQUIRED
```

Out of scope: external identity/issuer tokens, revocation mid-step.
