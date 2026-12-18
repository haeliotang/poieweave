# ICCR-III Round 8 Report — Resume State Application (NEGATIVE RESULT)

Baseline `e4ced379`.

Hypothesis: applying `apply_all_step_materials` to `&mut committed` in the resume
checkpoint branch (instead of `&mut current`, later overwritten by
`current = committed`) would preserve native lifecycle state.

Result: local `n21r_checkpoint` (69) and `canonical_bridge` (53) passed, but main CI
failed 9 Linux conformance jobs (e.g. N21-R checkpoint/resume v11
`M2_FAILED_ASSET_FORGOTTEN PASS FAILED_ASSET_REUSED`). The change altered
resume/event contract semantics expected by existing artifacts, not just a
missing state. Reverted; no code merged. E1 remains open and requires a
coordinated trace/lifecycle serialization design plus updated conformance
expectations, not a one-line state-threading fix.

No test count change (ICCR 260; library 988; total 1004).
