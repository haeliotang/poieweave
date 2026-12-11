# ICCR-II Phase 18 Report — Long-Run Expansion Classes

Baseline `40f9b194`.

- Single canonical-native run per policy, 3 production cycles, identical initial
  state (ore 15) and horizon.
- Baseline: 4 parts/cycle.
- Positive: expansion creates a press with an added efficient capability; 6
  parts/cycle with the same ore consumption -> Positive.
- Zero: expansion adds equipment but output stays 4/cycle with extra ore
  consumption -> Zero.
- Negative: expansion consumes steel for equipment without selecting the
  efficient route; output 2/cycle -> Negative.
- Test `multi_cycle_expansion_positive_and_zero_classes` (now covers all three
  classes).
- No engine semantic change; v49 remains chain head.
