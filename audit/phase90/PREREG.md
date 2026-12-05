# Poieweave P90 — Energy Ledger Tail Double-Count Fix

Baseline `dae31ccb`.

```text
tail energy double-count removed                 VERIFIED
one-hour ledger == inventory delta               VERIFIED
long-horizon ledger reconciles inventory delta   VERIFIED
v33 freeze / v34 successors                      VERIFIED
```

Canonical semantics change: tail flow is counted once.
