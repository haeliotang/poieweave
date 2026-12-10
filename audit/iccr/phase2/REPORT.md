# ICCR Phase 2 Report — Independent Python Oracle Cross-Check

Baseline `431dcd26`.

Added:

- `crates/poie-iccr/src/bin/iccr-cli.rs`: JSON closure/executable/bootstrap CLI;
- `audit/iccr/phase2/oracle.py`: independent Python structural closure and
  inclusion-minimal bootstrap search (separate implementation, no Rust calls);
- `audit/iccr/phase2/cases/*.json`: 4 pre-registered cases;
- `crates/poie-iccr/tests/oracle_crosscheck.rs`: runs the Python oracle as a
  subprocess and compares capabilities, producible resources, producible
  equipment and bootstrap candidate sets against the Rust crate.

Result: all four cases match. This is a Gate 6 slice (structural/bootstrap
only); executable quantity/time semantics are not yet cross-checked.

Certificate impact: adding the CLI dependency changes `Cargo.lock`; v37 was
frozen at `audit/iccr/phase2/historical/v37-certificate-hashes.json` and 41
v38 successors were issued. v38 verifier and tamper controls pass.
