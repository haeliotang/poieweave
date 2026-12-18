# ICCR-III Round 24 — Expansion Proposal Structure Revalidation

Baseline `58ba8481`. Pre-registered acceptance:
- `ExpansionProposal::validate_structure` re-checks additions non-empty, positive finite construction duration, and failure mode per added asset for struct-literal proposals bypassing `load`;
- test valid loaded proposal passes, clearing failure modes fails; existing expansion suites green.
