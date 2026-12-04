# Poieweave P46 — Canonical Dynamic Graph Execution

Baseline `9a12951f`.

```text
new graph executed through canonical event loop      VERIFIED (scoped)
dynamic authorization binds original checkpoint+graph VERIFIED
completed task replay rejected                       VERIFIED
persistent multi-round dynamic checkpointing         NOT ESTABLISHED
```

The dynamic execution path extends a local checkpoint copy with new task ids;
it does not persist a new checkpoint lineage across rounds.
