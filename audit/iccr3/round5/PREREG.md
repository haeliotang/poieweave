# ICCR-III Round 5 — Exact Integer Planning Fail-Closed

Baseline `a872ca25`. Pre-registered acceptance:
- `production_plan` rejects non-integer recipe / initial inventory amounts with `UnsupportedAmount` instead of rounding into a different plan;
- `iccr-user-run` exits non-zero and reports `feasible:false` for the fractional scenario;
- regression tests added; ICCR suite green.
Out of scope: engine resume/lifecycle/robot fixes this round.
