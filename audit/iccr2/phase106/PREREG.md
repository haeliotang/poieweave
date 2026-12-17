# ICCR-II Phase 106 — Two-Phase Quorum Lock Protocol Safety

Baseline `aafaaee2`.

Pre-registered acceptance:

```text
two-phase promise/accept commit at quorum                     REQUIRED
one offline acceptor still permits quorum                     REQUIRED
minority partition cannot commit                              REQUIRED
higher-ballot leader adopts intersection accepted value       REQUIRED
locked acceptor rejects conflicting value                     REQUIRED
real multi-host networked protocol / liveness                 NOT YET
```

Out of scope: stable storage, view change, leader election, network timeouts.
