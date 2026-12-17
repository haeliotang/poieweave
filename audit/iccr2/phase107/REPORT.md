# ICCR-II Phase 107 Report — Two-Phase Quorum Protocol over TCP

Baseline `6cc105ce`.

- Added `tcp_quorum_protocol` integration tests: stateful TCP acceptor threads
  keep `Acceptor` state across connections; leader sends promise/accept JSON
  messages over localhost sockets and commits at quorum.
- Tests: two consecutive leader rounds over TCP commit alpha at height 1
  (4 accepts) then height 2 with a beta proposal adopts alpha from promise
  replies (4 accepts) and every acceptor's accepted log contains only alpha;
  only two reachable acceptors cannot reach quorum; three reachable acceptors
  commit at height 7.
- This is localhost TCP with manually omitted addresses. Real multi-host
  deployment, failover, timeout/retry, stable storage and liveness remain
  NOT ESTABLISHED.
- No canonical engine change; v56 remains chain head.
