# ICCR-II Phase 44 Report — Sustainability Scope Classification

Baseline `c5f8104e`.

- Added `sustainability_scope` with four explicit levels: finite horizon,
  bounded state space, infinite-state subclass, general.
- `supported_scopes` only promotes a finite-horizon result to finite horizon;
  bounded-region and inductive-subclass results are reported at their own level;
  `General` requires a non-empty explicit proof certificate.
- Tests: finite horizon does not upgrade; bounded and inductive levels are
  separate; general requires a certificate.
- No general sustainability proof or certificate is produced; the final target
  keeps Gate 5 PARTIAL.
- No engine change; v53 remains chain head.
