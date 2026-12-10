# ICCR Phase 15 Report — Recovery Policy and Final Audit

Baseline `142e85bb`.

Added `run_with_recovery`:

- normal production cycles exclude commissioning/replacement recipes;
- if a required capability is missing after a cycle, the policy applies the
  first legal verified-equipment recipe and records a `RecoveryEvent`;
- if no legal replacement exists, capability remains lost.

Test `recovery_policy_restores_missing_capability` covers failure -> explicit
replacement -> verified capability restored.

Added `audit/iccr/FINAL-AUDIT.md`: gate status, required evidence checklist,
remaining gaps, and verification summary. No gap is promoted to PASS by
wording.
