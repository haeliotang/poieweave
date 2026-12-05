# Poieweave Capability and Evidence Matrix

Baseline: S5-V N31 `80b21230`; current main: `36f16e20`.

This matrix is the single index for what is executable, what is independently
verified, what is explicitly not established, and what is externally blocked.

## Verified capabilities

| Capability | Status | Evidence |
| --- | --- | --- |
| canonical static DAG, multi-step tasks | VERIFIED (SCOPED) | `audit/phase32`–`audit/phase34` |
| runtime step-level closure release | VERIFIED (SCOPED) | `audit/phase36` |
| capacity >1 scheduling/execution | VERIFIED (SCOPED) | `audit/phase37` |
| capacity failure interrupts repair | VERIFIED (SCOPED) | `audit/phase38` |
| canonical dynamic graph execution from checkpoint | VERIFIED (SCOPED) | `audit/phase46` |
| dynamic round auth + attempt + lineage binding | VERIFIED (SCOPED) | `audit/phase56` |
| round journal, atomic attempt record, two-phase round | VERIFIED (SCOPED) | `audit/phase57`–`audit/phase59` |
| checkpoint/round bundle, lease+bundle commit | VERIFIED (SCOPED) | `audit/phase60`–`audit/phase61` |
| controlled crash-point bundle audit | VERIFIED (SCOPED) | `audit/phase62` |
| full checkpoint serialization/recovery | VERIFIED (SCOPED) | `audit/phase50` |
| SIGKILL crash audit, concurrent writer observation | VERIFIED (SCOPED) | `audit/phase51`–`audit/phase52` |
| fenced writer lease, expiry/takeover | VERIFIED (SCOPED) | `audit/phase53`–`audit/phase54` |
| two-site lease partition safety | VERIFIED (SCOPED) | `audit/phase42`, `audit/phase55` |
| bounded recursive production accounting | VERIFIED (SCOPED) | `audit/phase35` |
| bounded-observation maintenance | VERIFIED (SCOPED) | `audit/phase39` |
| state-driven DAG replanning simulation | VERIFIED (SCOPED) | `audit/phase40` |
| bounded multi-attempt authorization | VERIFIED (SCOPED) | `audit/phase41` |
| independent step inventory ledger | VERIFIED (SCOPED) | `audit/phase45` |
| canonical DAG scheduler conformance (128 graphs) | VERIFIED (SCOPED) | `audit/phase33` |
| step-timed material flow (explicit groups) | VERIFIED (SCOPED) | `audit/phase66` |
| strict certificate / replay verification | VERIFIED | `audit/phase29`–`audit/phase30` |
| v1–v29 certificate chain | FROZEN / VERIFIED | `docs/research/canonical-claim-certificate-index-v29.json` |

## Explicitly not established

```text
GENERAL REPLANNING VALIDITY
ARBITRARY TASK-GRAPH VALIDITY
MULTI-ATTEMPT REPLANNING (beyond bounded scoped experiments)
AUTONOMOUS AUTHORIZATION
LEVEL 3 PLANNING INDEPENDENCE
DISTRIBUTED EXACTLY-ONCE
FULL S2 CROSS-MODEL VALIDITY
PHYSICAL-WORLD CORRECTNESS
INDUSTRIAL SAFETY CERTIFICATION
dynamic graph material flow
real distributed consensus / network partition transport
```

## Externally blocked

| Capability | Reason |
| --- | --- |
| cross-host real partition | no second host / isolated container network |
| hardware power-loss durability | no controlled power-loss/block-device fault rig |
| physical industrial validation | no hardware-in-the-loop or testbed |
| industrial safety certification | no external certification body |

These are recorded as BLOCKED, not as PASS. No hardware, physical, external
review or certification result is claimed.

## How to reproduce

```bash
cargo test -q -p poie-viability --test n21r_checkpoint
cargo test -q -p poie-viability --test checkpoint_crash
cargo test -q -p poie-viability --lib
./scripts/check-all.sh
```
