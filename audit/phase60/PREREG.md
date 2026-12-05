# Poieweave P60 — Checkpoint + Round Cross-File Transaction

Baseline `a8fd3cd4`.

```text
stage holds checkpoint + round record         VERIFIED
intent marks stage ready                      VERIFIED
commit renames stage -> bundle                VERIFIED
crash after intent recovered                  VERIFIED
crash before intent fails closed              VERIFIED
power-loss durability                         NOT ESTABLISHED
```

Additive module only; canonical semantics unchanged; v29 stands.
