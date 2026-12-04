# Poieweave P41 — Bounded Multi-Attempt Authorization

Baseline `780f13e1`.

```text
file-backed attempt budget                     VERIFIED
crash between attempt claim and commit         VERIFIED (next attempt allowed)
attempt budget exhaustion fail-closed          VERIFIED
duplicate/committed authorization blocked      VERIFIED
new task-graph generation                      NOT ESTABLISHED
```

Additive engine API only; legacy execution path unchanged. v28 frozen, v29
successors issued.
