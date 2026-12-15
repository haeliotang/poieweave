# ICCR-II Phase 59 Report — User Plan-to-Run CLI

Baseline `49b27380`.

- Added `poie-user-run <model.toml> <plan.json>`: reads the machine-readable plan
  produced by `iccr-plan-check`, builds explicit canonical tasks, and executes
  them through `run_engine_with_repair_group_native`.
- Test: a user ore→steel model plus `{"feasible":true,"steps":[{"recipe":"smelt","runs":1}]}`
  executes to CompletedHorizon with steel inventory 1 and no created assets.
- Single-command orchestration and interactive authoring remain NOT ESTABLISHED.
- No engine change; v53 remains chain head.
