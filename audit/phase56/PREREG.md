# Poieweave P56 — Dynamic Round Authorization + Attempt + Lineage Binding

Baseline `040400ff`.

```text
dynamic auth bound to checkpoint + graph        VERIFIED
attempt slot bound to execution + auth          VERIFIED
two rounds execute with attempts 1 and 2        VERIFIED
third attempt exhausts budget                   VERIFIED
old authorization on new checkpoint rejected    VERIFIED
```

Additive orchestration module only; canonical semantics unchanged; v29 stands.
