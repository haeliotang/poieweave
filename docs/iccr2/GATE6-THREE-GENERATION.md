# ICCR-II Gate 6 — Three-Generation Native Reproduction (first experiment)

Status: PARTIAL. A canonical-native three-generation reproduction experiment now
runs with lineage tracking.

## Experiment

- one verified bootstrap press provides `stamp`;
- `make-press` consumes steel, requires `stamp`, and natively creates a verified
  press (`verified_on_completion`);
- capability enforcement prefers the most recently created healthy provider, so
  generation N+1 is produced by generation N;
- `CreatedAsset.parents` records the provider(s) actually used;
- `Model.asset_lineage` stores creation lineage.

Observed chain (test `three_generation_native_reproduction_tracks_lineage`):

```text
bootstrap -> press gen1 -> press gen2 -> press gen3
```

All three presses are created by the canonical step transaction; no adapter
post-injection is used.

## Not implemented

```text
persisted lineage across checkpoint/resume                  NOT ESTABLISHED
service-loss/failure during three-generation run            NOT ESTABLISHED
three long-run expansion classes                            NOT ESTABLISHED
random failures + scarcity closed-loop replanning           NOT ESTABLISHED
```
