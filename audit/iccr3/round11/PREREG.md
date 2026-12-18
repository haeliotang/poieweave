# ICCR-III Round 11 — Close M-level Planner Authorization and Visiting Leak

Baseline `9b10afc5`. Pre-registered acceptance:
- `ensure_equipment` removes visiting marker on every failure/exit path;
- authorized recipe producing a disallowed equipment kind or disallowed capability is rejected Unauthorized;
- regression added; suites green.
