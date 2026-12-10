# ICCR Scoped Completion Declaration

Date: 2026-12-11. Baseline `f59ab59c`; canonical chain head `v40`.

## Declared status

**INDUSTRIAL CAPABILITY CLOSURE AND RECURSIVE REPRODUCTION — ESTABLISHED (SCOPED)**

This declaration applies only to the implemented `iccr-model/1` and the
software/model evidence in this repository. It is not an industrial, physical,
safety or certification claim.

## Published scope artifacts

- model spec: `docs/iccr/ICCR-MODEL-SPEC-v1.md`
- formal model: `docs/iccr/GATE0-FORMAL-MODEL.md`
- final scoped report: `docs/iccr/ICCR-FINAL-SCOPED-REPORT.md`
- final acceptance audit: `audit/iccr/FINAL-AUDIT.md`
- claim records: `audit/iccr/phase1` … `phase19`
- certificate chain: `v1`–`v40`, indexes under `docs/research/`
- scale evidence: `audit/iccr/phase7/scale.json`
- reproducible certificate: `experiments/iccr/` + `scripts/verify-iccr-report.py`

## Gate disposition

| Gate | Disposition |
| --- | --- |
| 0 formal model | ESTABLISHED (SCOPED) |
| 1 production hypergraph | ESTABLISHED (SCOPED) |
| 2 closure solver | ESTABLISHED (SCOPED) |
| 3 recursive runtime | PARTIAL — adapter/preflight/recovery; engine-native asset creation and enforcement NOT ESTABLISHED |
| 4 sustainable reproduction | PARTIAL — finite-horizon and bounded inductive; unbounded proof NOT ESTABLISHED |
| 5 net expansion | ESTABLISHED (SCOPED) — positive/zero/negative cases |
| 6 independent validation | PARTIAL — independent oracle, randomized agreement, properties, mutation, minimizer; exhaustive mutation and exact random firing-trace comparison NOT ESTABLISHED |
| 7 virtual ecosystem | PARTIAL — deterministic + transport/repair + seeded stochastic; canonical-native long-run ecosystem NOT ESTABLISHED |
| 8 integration/evidence | PARTIAL — spec, CLI, reports, certificate, planner compatibility; full plan/expansion integration NOT ESTABLISHED |

## Preserved unresolved issues

```text
canonical engine-native asset creation                      NOT ESTABLISHED
canonical engine-native capability enforcement              NOT ESTABLISHED
full poie-plan / poie-expansion semantic integration        NOT ESTABLISHED
unbounded/infinite-state sustainability proof               NOT ESTABLISHED
exhaustive mutation score                                   NOT ESTABLISHED
all-depth infeasibility proof                               NOT ESTABLISHED
exact randomized firing-trace comparison                    NOT ESTABLISHED
physical calibration / safety certification                 BLOCKED
```

No unresolved item is promoted to PASS. External physical validation remains
BLOCKED and does not invalidate the scoped software/model result.

## Verification at declaration

```text
main CI green at da7e44d7 (and branch PR checks)
detached clean check-all green
cargo test -p poie-iccr: 56 unit + 7 integration
certificate verifiers v37–v40 pass
```
