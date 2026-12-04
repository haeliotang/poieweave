# Poieweave P43 — Dynamic Graph Authorization Binding

Baseline `891f9341`.

```text
fresh authorization binds state hash + graph hash    VERIFIED
wrong state / wrong graph rejected                   VERIFIED
same authorization replay rejected                   VERIFIED
new state requires new authorization                 VERIFIED
canonical resume with new graph                       NOT ESTABLISHED
```

Additive module only; canonical execution semantics unchanged; v29 stands.
