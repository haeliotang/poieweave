# ICCR-II Phase 106 Report — Two-Phase Quorum Lock Protocol Safety

Baseline `aafaaee2`.

- Added `quorum_protocol`: acceptors track promised height and accepted value;
  a leader collects promises at a height, adopts the highest accepted value in
  the promise quorum (or its proposal), then requests accepts. Acceptors reject
  lower ballots and reject values conflicting with an already accepted value.
- Tests: normal 2-phase commit (all 4 acceptors accept, quorum 3); one offline
  acceptor still reaches quorum; 2-node minority cannot commit; after alpha is
  committed a higher-ballot leader proposing beta adopts alpha from the
  intersection; lower ballot promise is rejected and a conflicting accept is
  locked out.
- This is a safety model of a two-phase quorum lock protocol. Networked
  multi-host transport, stable storage, leader election, view change and
  liveness under partition remain NOT ESTABLISHED.
- No canonical engine change; v56 remains chain head.
