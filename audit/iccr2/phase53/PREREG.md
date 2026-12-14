# ICCR-II Phase 53 — External Issuer Identity Tokens

Baseline `1d1c60d6` (main after phase52 merge: `4b36a173`).

Pre-registered acceptance:

```text
self-contained SHA-256 / HMAC-SHA-256 known vectors        REQUIRED
signed token binds issuer/asset/capability/validity/nonce  REQUIRED
tampered subject/capability rejected                       REQUIRED
expired / unknown issuer rejected                          REQUIRED
revoked issuer or nonce rejected                           REQUIRED
wiring into canonical step enforcement                     NOT YET
production KMS / real issuer trust anchors                 NOT YET
```

Out of scope: production key management, external CA integration.
