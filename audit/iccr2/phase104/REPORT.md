# ICCR-II Phase 104 Report — Authenticated Quorum Certificates

Baseline `1788ef31`.

- Added `quorum_certificate`: HMAC-SHA-256 authenticated votes over
  `height:value`; certificates require `required` distinct valid validators;
  duplicate/unknown/short/tampered votes are rejected; equivocation detection
  reports validators that signed more than one value at a height.
- Tests: 3-of-4 certificate verifies; 2 votes, duplicate signer, unknown
  signer and tampered MAC/value/height are rejected; two conflicting 3-of-4
  quorums expose their 2-member intersection as double-signers, and every pair
  of 3-subsets of 4 intersects in at least 2 members; honest single-value
  signing has no equivocation.
- This is a cryptographic safety model. Real multi-host consensus, liveness
  under partition, leader election and Byzantine network behavior remain NOT
  ESTABLISHED.
- No canonical engine change; v56 remains chain head.
