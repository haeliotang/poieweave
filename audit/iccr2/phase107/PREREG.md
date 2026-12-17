# ICCR-II Phase 107 — Two-Phase Quorum Protocol over TCP

Baseline `6cc105ce`.

Pre-registered acceptance:

```text
TCP carriers for promise and accept messages                     REQUIRED
two-phase commit across 4 acceptors (quorum 3)                   REQUIRED
higher-ballot leader adopts accepted value over TCP              REQUIRED
two reachable acceptors cannot commit; three can                 REQUIRED
real multi-host deployment / failover / timeout / liveness        NOT YET
```

Out of scope: node crash/restart, stable storage, timeout retry, view change.
