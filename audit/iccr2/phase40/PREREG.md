# ICCR-II Phase 40 — Legacy vs Native Semantic Difference Reproduction

Baseline `cb72a97d`.

Pre-registered acceptance:

```text
legacy TOML model (no new sidecars) loads unchanged          REQUIRED
legacy defaults: native_semantics=false, empty authorizations REQUIRED
same model with native_semantics=true + creates_asset        REQUIRED
legacy run creates no asset; native run creates one           REQUIRED
additive schema migration documented                          REQUIRED
full historical corpus re-run                                 NOT YET
```

Out of scope: exhaustive historical corpus differential.
