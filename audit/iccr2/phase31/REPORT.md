# ICCR-II Phase 31 Report — Authorization-Bounded Planning

Baseline `13b97dcc`.

- Added `PlanningAuthorization` (allowed capabilities + equipment kinds) and
  `plan_production_authorized`.
- The recursive planner rejects out-of-boundary capabilities/equipment with an
  explicit `Unauthorized` error that is not confused with `Unreachable`.
- Tests: in-boundary plan succeeds; missing capability -> Unauthorized; missing
  equipment kind -> Unauthorized.
- No engine change; v52 remains chain head.
