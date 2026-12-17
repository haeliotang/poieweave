# ICCR-II Phase 104 — Authenticated Quorum Certificates and Equivocation Detection

Baseline `1788ef31`.

Pre-registered acceptance:

```text
HMAC authenticated votes, distinct validator quorum              REQUIRED
tampered vote / wrong value / wrong height rejected             REQUIRED
conflicting 3-of-4 quorums expose overlapping double-signers    REQUIRED
real multi-host consensus / liveness / Byzantine network         NOT YET
```

Out of scope: networked consensus, view changes, leader election, clock skew.
