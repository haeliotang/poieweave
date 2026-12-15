# ICCR-II Phase 67 Report — Single-Command User Runner

Baseline `f53e4242`.

- Added `iccr-user-run <model.toml> <target-resource>`: loads the user model,
  converts it to the ICCR graph, plans the target, derives canonical tasks and
  executes them, emitting one JSON document with plan, termination, final
  inventory and created count.
- `poie-iccr` now depends on `poie-viability` directly to host this unified
  entry point; engine semantics unchanged.
- Test: user ore→steel model executes to CompletedHorizon with steel 1; unknown
  target exits zero with feasible false (exit 1).
- Dynamic replanning inside the unified runner remains NOT ESTABLISHED.
- v54 frozen; v55 issued (41 certificates); verifier/tamper controls wired.
