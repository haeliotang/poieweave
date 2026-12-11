# ICCR-II Gate 7 — Independent Reference Executor (first slice)

Status: PARTIAL. An independent Python reference executor now reproduces the
canonical native creation/lineage trace for the three-generation experiment.

## Verified fields

For the pre-registered three-generation scenario, the reference matches:

- created asset ids and kinds;
- creation status (Unknown vs Available);
- parent/lineage ids (capability providers + occupied assets);
- creation step time (`at_s`);
- final inventory of consumed/produced resources (`ore`, `steel`).

## Reference implementation

`audit/iccr2/reference_executor.py` is a separate Python implementation (no Rust
calls): deterministic sequential tasks, provider selection (newest healthy),
native creation ids `created-<process>-p<task>-s0-<spec>-<count>`.

## Not verified yet

```text
full event trace (all resource release/occupancy events)   NOT ESTABLISHED
failure/repair traces                                      NOT ESTABLISHED
energy ledger equality                                     NOT ESTABLISHED
random production graphs                                   NOT ESTABLISHED
semantic mutants / counterexample reduction                NOT ESTABLISHED
checkpoint/resume equality                                 NOT ESTABLISHED
```
