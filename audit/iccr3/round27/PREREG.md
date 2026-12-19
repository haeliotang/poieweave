# ICCR-III Round 27 — Strict Runner Wrapper (E2 Opt-In)

Baseline `41382ec3`. Pre-registered acceptance:
- new `strict_runner` entry pre-validates group occupancy then delegates to unchanged legacy engine;
- failed occupied asset rejected before engine call;
- legacy API untouched; viability lib and clippy green.
