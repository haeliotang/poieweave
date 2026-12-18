# ICCR-III Round 2 — Gate 0 Planner/Executor Safety Fixes

Baseline `5c2df65e`. Pre-registered acceptance:
- `iccr-user-run` must report `executed:true` only when termination is CompletedHorizon AND target postcondition is met; otherwise non-zero exit.
- `production_plan` must not grant capability from unverified equipment; failed producer attempts must roll back; run budget must count repeated runs; authorization must not bypass via initial equipment and must report Unauthorized for capability-producer paths.
- Regression tests for each; existing suite and check-all remain green.
Out of scope this round: lossy graph_from_model, exact_plan requires_equipment/health, temporal/expansion/poie-plan semantic alignment.
