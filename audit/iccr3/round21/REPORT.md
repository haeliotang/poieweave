# ICCR-III Round 21 Report — Correct Process Energy Flow Semantics

Baseline `5518b2fa`.

- E3 second half: legacy `engine.rs` step-material loops subtract
  electric-energy *outputs* and count them as consumption.
- New module `energy_flows_v2.rs` (`process_flow_delta`,
  `apply_process_flow_delta`) implements correct semantics: energy inputs
  consume inventory; energy outputs add inventory and are tracked as
  `energy_out_j`; non-energy material flows keep sign; insufficient inputs fail
  closed before mutation.
- Added `electric_energy_outputs_add_inventory_and_inputs_consume_it`:
  base08 recharge-energy adds its full output; an electric-energy consumer
  decreases inventory by its input.
- Legacy engine untouched (v57 hash); E3 remains PARTIAL; new engine version
  must call this module.
- viability lib 270 tests; clippy? (checked fmt/test; CI will verify). Counts:
  viability 366 → 367; library 997 → 998; total 1013 → 1014.
