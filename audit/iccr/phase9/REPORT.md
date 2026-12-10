# ICCR Phase 9 Report — Versioned Evidence and Certificate

Baseline `50dd6c61`.

Added:

- [ICCR-MODEL-SPEC-v1.md](../../../docs/iccr/ICCR-MODEL-SPEC-v1.md): versioned graph
  JSON, report schema, exactness table, limitations;
- `poie-iccr/src/report.rs`: `build_report` with schema/version/FNV-1a hash,
  closure, bootstrap, executable witness, reproduction and sustainability;
- `iccr-certificate` CLI;
- `experiments/iccr/gate3-case.json` + `run.sh` + committed `report.json`;
- `scripts/verify-iccr-report.py`: independent hash/schema verification;
- capability-matrix ICCR rows and v39 chain pointer.

Verification: `run.sh` produces the report and the Python checker confirms the
exact case-file FNV hash and schema. Report generation is deterministic.
