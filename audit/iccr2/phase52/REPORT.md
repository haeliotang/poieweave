# ICCR-II Phase 52 Report — Mid-Run Authorization Revocation

Baseline `1edc60d6`.

- Test `authorization_expiry_mid_run_revokes_remaining_steps`: two sequential
  10 s steps require capability `make`; the authorization expires at 15 s.
  - The first step commits (10 s) and produces one marker.
  - The second step is blocked at its completion boundary by
    `capability_missing` because the authorization is no longer valid.
  - With expiry at 1000 s the same group completes the horizon.
- External issuer / identity tokens and explicit revocation events remain NOT
  ESTABLISHED.
- No engine change; v53 remains chain head.
