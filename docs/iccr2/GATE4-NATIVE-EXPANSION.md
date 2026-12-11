# ICCR-II Gate 4 — Native Net Expansion (first slice)

Status: PARTIAL. Expansion accounting now compares actual canonical-native runs
against a no-expansion baseline at the same initial state/horizon.

## Metrics

- executable output of the target resource;
- completed capability tasks;
- raw-material consumption (initial inventory depletion only);
- process energy;
- created/commissioned equipment, repair/scrap events.

## Verdict rule (conservative)

```text
Negative  lost output or completed capability work
Zero      no additional executable output, or output bought by extra consumption
Positive  higher output, no capability-work loss, no raw-material/energy increase
```

Equipment count delta is reported but never sufficient for Positive.

## Verified cases

- actual canonical runs: baseline (no press creation, no part) vs expanded
  (creates press, stamps part) -> Positive with equal raw `ore` consumption;
- identical run -> Zero;
- reversed comparison -> Negative.

## Not implemented

```text
construction-period service loss accounting            NOT ESTABLISHED
opportunity cost of occupied equipment                 NOT ESTABLISHED
long-term maintenance/depreciation projection          NOT ESTABLISHED
external dependency delta                              NOT ESTABLISHED
future reproduction potential valuation                NOT ESTABLISHED
poie-expansion unified integration                     NOT ESTABLISHED
```
