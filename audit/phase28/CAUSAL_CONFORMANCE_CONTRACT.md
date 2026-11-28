# Causal Conformance Contract

Reference expected is derived from the task contract before any execution.
Canonical, FMI and C/fmpy are adjudicated separately. Every difference records
a `first_divergence`; missing observations are `NOT_OBSERVED`, never PASS.
`unexplained_critical_divergence` is computed from the comparison, not written
as a constant.
