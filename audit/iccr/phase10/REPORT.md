# ICCR Phase 10 Report — Executable Oracle, Properties, Mutation, Positive Expansion

Baseline `a346c44c`.

## Executable oracle

`audit/iccr/phase2/oracle.py` now includes an independent integer BFS
implementation of executable bootstrap search. The cross-check test compares
Rust and Python candidate sets on all four pre-registered cases; all agree.

## Property/mutation tests

`properties.rs`:

- closure monotone under inventory increase;
- closure idempotent on saturated inventory;
- 20 seeded randomized monotonicity checks;
- executable witness replay is legal and reaches the target;
- verified-flag mutation removes capability.

## Positive net expansion (new)

`redundant_press_can_be_positive_when_total_inventory_is_preserved`: with the
same initial inventory, a redundant verified press maintains the required
capability-cycles while total final inventory is preserved. It reports
`Positive` with gained capability and no lost capability. This supersedes the
earlier NOT ESTABLISHED status for the scoped accounting model.

## Counts

```text
poie-iccr: 49 tests (45 unit + 1 oracle + 3 canonical bridge)
```
