# ICCR-III Round 23 — net_expansion Verdict Accounting (Review M2)

Baseline `f1df5039`. Pre-registered acceptance:
- `net_expansion` no longer adds heterogeneous resource units into a scalar verdict;
- Positive requires every per-resource final inventory non-decreasing, consumed_delta <= 0, maintenance_delta <= 0, positive capability-cycle delta;
- free extra press test updated to reject Positive; expansion tests green.
