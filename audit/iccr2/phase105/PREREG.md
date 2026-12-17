# ICCR-II Phase 105 — Localhost TCP Quorum Exchange

Baseline `f1a11329`.

Pre-registered acceptance:

```text
real TCP sockets exchange signed votes between local processes/threads  REQUIRED
3-of-4 quorum certificate verifies over TCP votes                      REQUIRED
only 2 live acceptors -> certificate rejected                           REQUIRED
conflicting TCP quorums expose double-signers                           REQUIRED
real multi-host deployment / network partition / clock skew             NOT YET
```

Out of scope: multi-host deployment, view change, liveness, Byzantine network.
