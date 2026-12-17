# ICCR-II Phase 105 Report — Localhost TCP Quorum Exchange

Baseline `f1a11329`.

- Added integration tests `tcp_quorum`: acceptor threads bind real TCP sockets
  on 127.0.0.1, receive a JSON vote request, HMAC-sign the vote and return it;
  a coordinator collects votes and builds/verifies quorum certificates.
- Tests: three live acceptors (a,b,c) form a valid 3-of-4 certificate for
  `commit-blue` with d offline and no equivocation; with only a,b live the
  certificate is rejected; asking a,b,c for both `alpha` and `beta` over TCP
  produces two valid certificates whose union exposes all three signers as
  double-signers.
- This is a real localhost socket exchange, not a multi-host deployment.
  Network partitions, clock skew, liveness and Byzantine network behavior
  remain NOT ESTABLISHED.
- No canonical engine change; v56 remains chain head.
