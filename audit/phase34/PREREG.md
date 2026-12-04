# S5-V N34 — Canonical Multi-Step Plans

Baseline `b3cb6cf0`.

```text
multi-step explicit task                  VERIFIED (scheduler + engine)
task-level predecessor across steps       VERIFIED
step resources released by scheduler      VERIFIED (schedule only)
runtime step-level release                NOT ESTABLISHED
v25 freeze / v26 successors               VERIFIED (41 claims)
```

Scope: ordered process steps inside one task, scheduled sequentially; runtime
resource release remains task-granular.
