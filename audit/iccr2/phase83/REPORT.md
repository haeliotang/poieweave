# ICCR-II Phase 83 Report — Endogenous Price Feedback

Baseline `6990ac0b`.

- Added `price_feedback::MarketParams`: demand falls linearly with price;
  price updates by damping × excess demand normalized by supply, clamped to
  [min_price, max_price].
- Tests: balanced market keeps base price 10 (converged); shortage converges to
  endogenous equilibrium ≈ 20; surplus falls to price floor 5; excessive damping
  (2.5) oscillates without convergence and reports `equilibrium=None`.
- Multi-good general equilibrium and strategic agents remain NOT ESTABLISHED.
- No engine change; v55 remains chain head.
