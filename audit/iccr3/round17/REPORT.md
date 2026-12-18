# ICCR-III Round 17 Report — Generator Discovery Without Hardcoded IDs (NEGATIVE RESULT)

Baseline `2af89108`.

Hypothesis: in `survival.rs`, replace hardcoded `recharge-energy` / `pv-1`
with declared generation-process + healthy occupied-asset discovery.

Result: full `poie-viability --lib` 269 tests passed, but CI failed fmt/clippy/test
and several Linux conformance jobs (N7/N8/N10/N21-RH etc.) because the generalized
generator changed golden energy outputs for existing scenarios. Historical
conformance baselines cannot be silently rewritten, so the change was reverted.

No code merged; E3 hardcoded generator remains OPEN and needs explicit scenario/
baseline migration (or keep legacy semantics behind a model-version switch).
Counts unchanged: ICCR 266; viability 364; library 994; total 1010.
