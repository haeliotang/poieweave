# ICCR Phase 5 Report — Finite-Horizon Sustainability Certificate

Baseline `5ec6ca28`.

Added `crates/poie-iccr/src/sustainability.rs`:

- `Invariants { required_capabilities, min_inventory, min_health }`;
- `analyze` runs deterministic cycles and detects repeated state signatures
  (inventory, equipment id/kind/health/verified, capabilities);
- repeated state yields `CycleCertificate { start_cycle, period }` — a
  sufficient certificate, explicitly not a complete infinite-horizon decision;
- invariant violations for capabilities, inventory floors and health are
  reported;
- no-repeat within the bound is reported as `max_depth_without_repeat`, not as
  sustainability.

Tests: circular recycling reaches a periodic energy floor; wear degrades a
required capability; finite unused resource produces no repeat within bound;
energy-floor violation is reported. All pass.

## Non-claim

A successful finite run is never reported as sustainable; only an explicit
repeated-state certificate under the fixed policy is reported.
