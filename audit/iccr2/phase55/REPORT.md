# ICCR-II Phase 55 Report — External Price Changes

Baseline `f400ed54`.

- Extended `expansion_value` with `ExternalDependencyPrice` and
  `value_expansion_with_prices`: base and build-time dependency costs are
  computed separately and fed into the shared-horizon valuation.
- Tests: unchanged price reproduces material cost; a 9x build-time spike flips
  an otherwise positive expansion negative; a price drop improves net gain.
- Dynamic price schedules during canonical execution and endogenous pricing
  remain NOT ESTABLISHED.
- No engine change; v53 remains chain head.
