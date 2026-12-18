# ICCR-III Round 21 — Correct Per-Process Energy Flow Semantics (New Module)

Baseline `5518b2fa`. Pre-registered acceptance:
- new module `energy_flows_v2.rs` (not v57-bound) computes electric-energy inputs as consumption and outputs as generation/credit;
- applies to inventory fail-closed on insufficient inputs;
- test base08 generator adds energy, consumer subtracts energy; legacy engine untouched.
