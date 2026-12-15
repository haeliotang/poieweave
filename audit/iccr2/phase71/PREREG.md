# ICCR-II Phase 71 — Stale Writer-Lease Guard Recovery

Baseline `5a31b138`.

Pre-registered acceptance:

```text
guard older than lease TTL is reclaimed once                   REQUIRED
fresh guard still fails closed                                 REQUIRED
recovered writer can commit; guard removed                     REQUIRED
multi-host consensus / clock-skew fault tolerance              NOT YET
```

Out of scope: distributed clock skew handling, consensus.
