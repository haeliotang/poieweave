# S5-V P36 — Runtime Step-Level Resource Release

Baseline `47674a3e`.

```text
step observations on TaskResourceObservation     VERIFIED
runtime release per completed step                VERIFIED at checkpoint
task-level predecessor to last step               VERIFIED (N34)
v26 freeze / v27 successors                       VERIFIED (41 claims)
```

Scope: TaskRelease lifecycle; only closure execution_dependencies are released
per step. Shared capacity in canonical execution remains out of scope.
