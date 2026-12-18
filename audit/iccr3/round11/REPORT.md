# ICCR-III Round 11 Report — Planner Visiting Leak and Output Authorization

Baseline `9b10afc5`.

- `ensure_equipment`: `visiting` marker now removed on SearchLimit, Unauthorized
  and final Unreachable exits (no stale recursion marker after failed attempt).
- `ensure_recipe`: when authorization is present, every verified equipment output
  is checked against allowed_equipment_kinds and its capabilities against
  allowed_capabilities; a recipe cannot smuggle a disallowed kind/capability by
  producing an allowed one.
- Added `authorized_recipe_cannot_create_disallowed_equipment_kind`.
  production_plan 16 tests pass.
- Corrected stale test name in CLAIMS.md (`...non_integer_planner_quantity`).
- Counts: ICCR 264 → 265; library 992 → 993; total 1008 → 1009.
- Remaining review items: grants not provider-bound; AlreadySatisfied bypasses
  engine run; dead ExactOutcome::Feasible; FINDINGS/NON-CLAIMS consolidation.
