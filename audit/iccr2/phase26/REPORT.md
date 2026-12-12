# ICCR-II Phase 26 Report — Capability Authorization

Baseline `d30cd8e5`.

- Added `capability_authorizations` to the shared `Model` (asset- or
  kind-scoped, with `valid_until_s`).
- Canonical step enforcement now requires a healthy Available provider **and**
  a valid authorization when any authorization entries are declared. An empty
  authorization set keeps legacy semantics.
- Tests:
  - valid asset authorization -> completed;
  - expired authorization -> Blocked;
  - natively created press capability requires kind authorization: with it the
    group completes; without it creation succeeds but the capability use is
    Blocked and no target part is produced.
- v49 frozen; v50 issued.
