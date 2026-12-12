# ICCR-II Phase 40 Report — Legacy/Native Semantic Difference

Baseline `cb72a97d`.

- Test `legacy_and_native_models_reproduce_the_semantic_difference` loads the
  same TOML model twice through `Model::load`:
  - legacy form: `native_semantics=false`, empty capability authorizations,
    default process quality/capacity fields; canonical run creates no asset;
  - migrated form with `native_semantics=true` and `creates_asset` on the
    make-press process: the same canonical run creates exactly one asset.
- This reproduces the adapter-era semantic gap and demonstrates that all ICCR-II
  semantics are additive and opt-in; legacy models keep prior behavior.
- Full historical corpus differential re-run remains NOT ESTABLISHED (the
  existing experiment replay in check-all covers frozen cases).
- No engine change; v53 remains chain head.
