# ICCR Phase 6 Report — Net Industrial Expansion Accounting

Baseline `127e5610`.

Added `crates/poie-iccr/src/expansion.rs`:

- `measure` runs a graph over a horizon and reports capability-cycles,
  service cycles, equipment count, final inventory, consumed resources and
  maintenance (health loss);
- `net_expansion` compares baseline and expanded graphs over the same horizon
  and reports gained/lost capabilities, equipment delta, inventory delta,
  consumed delta and maintenance delta;
- classification is conservative: equipment count alone is never positive;
  lost capability, lower service or inventory drawdown force Negative.

Tests: identical -> Zero; extra unrelated equipment -> Zero; lost capability
-> Negative; inventory drawdown cannot be Positive. All pass.

## Honest limitation

No Positive net-expansion case is established in this slice under the
same-initial-inventory, no-drawdown rule. Positive expansion requires
productive throughput that offsets capital and material drawdown; that is the
next Gate 5 slice, not claimed here.
